#pragma once
// Bot motion and judgement rules. Pure logic, no engine types (tested by Validation/motion-test.cpp).
//  1. GoalWatch   : notices a bot that walks in circles, i.e. moves but never gets closer to its goal.
//  2. Turn        : human-like turning (speeds up, slows down, slight overshoot) instead of fixed steps.
//  3. StormSlack  : how long a bot may stand still (heal) before the storm forces it to leave.
//  4. TargetScore : a visible opponent right next to the bot comes before a distant shooter.
// Distances are in game units (100 = 1 m), times in seconds.
#include <algorithm>
#include <cmath>

namespace SyndicateMotion {

// ---- 1. going in circles ----------------------------------------------------------------------
constexpr double GoalChanged = 1500.;   // the goal moved this far: it is a new goal
constexpr double GainNeeded = 300.;     // getting closer by this much counts as real progress
constexpr float  CirclingAfter = 12.f;  // seconds without real progress
constexpr double AreaRadius = 1500.;    // ...or never leaving this radius
constexpr float  AreaAfter = 20.f;      // for this long, even if the goal keeps changing

struct GoalWatch {
    bool Active = false;
    double GoalX = 0, GoalY = 0;        // goal when the watch started
    double Best = 0;                    // closest the bot has been to it
    double FailBest = 0;                // closest when it last failed
    float Stalled = 0;                  // seconds since Best last improved by GainNeeded
    double AreaX = 0, AreaY = 0; float AreaTime = 0; bool AreaReady = false;
    int Fails = 0;                      // failures in a row for this goal

    void Clear() { *this = GoalWatch{}; }

    // Returns true when the bot is going round in circles. Busy = fighting, healing, building, already on a
    // detour: the clocks pause and the goal is kept, because the bot is pointed elsewhere on purpose.
    bool Update(double X, double Y, double TX, double TY, float DT, bool Travelling, bool Busy) {
        if (Busy) return false;
        if (!Travelling) { Clear(); return false; }
        const double Gap = std::hypot(TX - X, TY - Y);
        if (!Active || std::hypot(TX - GoalX, TY - GoalY) > GoalChanged) {
            Active = true; GoalX = TX; GoalY = TY; Best = FailBest = Gap; Stalled = 0; Fails = 0;
        } else if (Gap < Best - GainNeeded) {
            Best = Gap; Stalled = 0;
            if (Fails > 0 && Best < FailBest - 1000.) Fails = 0;  // really past the obstacle
        } else Stalled += DT;
        if (!AreaReady || std::hypot(X - AreaX, Y - AreaY) > AreaRadius) { AreaReady = true; AreaX = X; AreaY = Y; AreaTime = 0; }
        else AreaTime += DT;
        if (Stalled < CirclingAfter && AreaTime < AreaAfter) return false;
        ++Fails; FailBest = Best; Best = Gap; Stalled = 0; AreaTime = 0; AreaReady = false;
        return true;
    }
};
// Each failed attempt goes around wider, on the other side.
inline double DetourLength(int Fails) { return 1500. * (std::clamp)(Fails, 1, 4); }
inline float DetourSeconds(double Length) { return float(Length / 520. + .8); }
inline double DetourSide(int Fails) { return Fails % 2 ? 1. : -1.; }

// A bot shut in a small place (a room whose way out it cannot use) while it wants to be somewhere else.
constexpr double TrapRadius = 800.;
constexpr float  TrapAfter = 45.f, TrapRetry = 10.f;
struct TrapWatch {
    double X = 0, Y = 0; float Time = 0; bool Ready = false;
    // True when it has stayed inside TrapRadius for TrapAfter seconds; then again every TrapRetry seconds.
    // Seconds spent on something it does on purpose (Occupied) do not count.
    bool Update(double PX, double PY, float DT, bool WantsToLeave, bool Occupied) {
        if (!Ready || std::hypot(PX - X, PY - Y) > TrapRadius) { Ready = true; X = PX; Y = PY; Time = 0; return false; }
        if (Occupied) return false;
        Time = WantsToLeave ? Time + DT : (std::max)(0.f, Time - DT);
        if (Time < TrapAfter) return false;
        Time = TrapAfter - TrapRetry; return true;
    }
};

// ---- 2. turning -------------------------------------------------------------------------------
struct Turn { float Rate = 0; };        // current turning speed, degrees per second
constexpr float MaxTurnRate = 420.f, MaxTurnAccel = 2600.f;

// Shortest signed angle from From to To, in [-180, 180).
inline float AngleGap(float From, float To) {
    float A = std::fmod(To - From + 180.f, 360.f); if (A < 0) A += 360.f; return A - 180.f;
}
// A damped spring in small fixed steps, so the result does not depend on the server frame rate.
inline float StepYaw(Turn& T, float Yaw, float Wanted, float DT) {
    constexpr float Stiffness = 10.f, Damping = .78f;
    if (!std::isfinite(Yaw) || !std::isfinite(Wanted)) { T.Rate = 0; return std::isfinite(Wanted) ? Wanted : 0.f; }
    float Left = (std::clamp)(DT, 0.f, .5f);
    while (Left > 1e-5f) {
        const float H = (std::min)(Left, 1.f / 120.f); Left -= H;
        const float Gap = AngleGap(Yaw, Wanted);
        const float Accel = (std::clamp)(Stiffness * Stiffness * Gap - 2.f * Damping * Stiffness * T.Rate, -MaxTurnAccel, MaxTurnAccel);
        T.Rate = (std::clamp)(T.Rate + Accel * H, -MaxTurnRate, MaxTurnRate);
        Yaw += T.Rate * H;
        if (std::fabs(AngleGap(Yaw, Wanted)) < .15f && std::fabs(T.Rate) < 4.f) { Yaw = Wanted; T.Rate = 0; break; }
    }
    return Yaw;
}

// ---- 3. storm ---------------------------------------------------------------------------------
struct Storm {
    double X0 = 0, Y0 = 0, R0 = 0;      // circle now (or before it starts closing); R0 <= 0: no storm yet
    double X1 = 0, Y1 = 0, R1 = 0;      // circle it closes to
    float Start = 0, End = 0, Now = 0;  // server times
};
// Seconds until the closing circle passes over a point (0 = already in the storm, 1e9 = never).
inline float StormArrival(const Storm& S, double X, double Y) {
    const auto Outside = [&](double A) {
        return std::hypot(X - (S.X0 + (S.X1 - S.X0) * A), Y - (S.Y0 + (S.Y1 - S.Y0) * A)) > S.R0 + (S.R1 - S.R0) * A; };
    if (std::hypot(X - S.X1, Y - S.Y1) <= S.R1) return 1e9f;
    const double Length = double(S.End) - S.Start;
    if (Length <= 0 || S.Now >= S.End) return 0.f;
    if (S.R0 <= 0) return (std::max)(0.f, S.Start - S.Now);
    const double From = (std::clamp)((double(S.Now) - S.Start) / Length, 0., 1.);
    if (Outside(From)) return 0.f;
    double Lo = From, Hi = 1.;
    for (int I = 0; I < 24; ++I) { const double Mid = (Lo + Hi) / 2; (Outside(Mid) ? Hi : Lo) = Mid; }
    return float((std::max)(0., S.Start + Lo * Length - S.Now));
}
// Seconds the bot can still stand here: the storm must not reach it, and it must keep enough time to walk
// into the next circle before that has closed.
inline float StormSlack(const Storm& S, double X, double Y, double WalkSpeed = 420.) {
    const float Arrival = StormArrival(S, X, Y);
    if (Arrival >= 1e8f) return 1e9f;
    const double Walk = (std::max)(0., std::hypot(X - S.X1, Y - S.Y1) - S.R1 * .8) / (std::max)(1., WalkSpeed);
    return (std::max)(0.f, (std::min)(Arrival - 2.f, float(double(S.End) - S.Now - Walk)));
}

// ---- 4. who to fight --------------------------------------------------------------------------
constexpr double CloseRange = 1500.;    // 15 m
struct TargetView {
    double Distance = 0;
    bool Current = false, Shooter = false, SquadThreat = false, Heard = false, Downed = false;
    bool CloseVisible = false;          // standing, in sight and within CloseRange
};
// Lowest score is fought first: close shooter, close opponent, distant shooter, team's fight, noise, nearest.
inline double TargetScore(const TargetView& V) {
    double S = V.Current ? V.Distance * .75 : V.Distance;
    if (V.CloseVisible) S -= 60000.;
    if (V.Shooter) S -= 25000.;
    else if (V.SquadThreat && V.Distance < 6000.) S -= 15000.;
    else if (V.Heard && V.Distance < 6000.) S -= 6000.;
    if (V.Downed) S += 100000.;
    return S;
}
} // namespace SyndicateMotion
