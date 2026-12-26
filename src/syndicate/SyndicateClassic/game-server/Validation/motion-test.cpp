// Unit tests for bot motion and judgement rules (Erbium/Private/SpectraBots/BotMotion.h).
// Build and run:  cl /EHsc /std:c++17 motion-test.cpp && motion-test.exe
#include "../Erbium/Erbium/Private/SpectraBots/BotMotion.h"
#include <cstdio>
using namespace SyndicateMotion;
static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, msg); ++Failures; } } while (0)

// The rule used before: the stall clock starts over whenever the bot is 5 m from its last anchor.
struct OldRule { double AX = 0, AY = 0; float Stall = 0; bool Ready = false;
    bool Update(double X, double Y, float DT) {
        if (!Ready || std::hypot(X - AX, Y - AY) >= 500) { Ready = true; AX = X; AY = Y; Stall = 0; } else Stall += DT;
        return Stall >= 6.f; } };

int main() {
    { // The bot of the video: 34 s going round against a cliff, 13 m gained at most, goal 200 m away.
        GoalWatch W; OldRule O; float Seen = -1; bool OldSaw = false;
        for (float T = 0; T < 34.f; T += 1.5f) {
            const double A = T * .9, X = 600 * std::cos(A) + T * 10, Y = 600 * std::sin(A);
            if (O.Update(X, Y, 1.5f)) OldSaw = true;
            if (W.Update(X, Y, 20000, 0, 1.5f, true, false) && Seen < 0) Seen = T;
        }
        CHECK(!OldSaw, "the old rule misses a bot walking in circles");
        CHECK(Seen > 0 && Seen <= 20.f, "the new rule notices it within 20 s");
    }
    { // Normal walking and a real way round an obstacle are never flagged.
        GoalWatch W; bool Hit = false;
        for (float T = 0; T < 60.f; T += 1.5f) Hit |= W.Update(T * 420, 0, 40000, 0, 1.5f, true, false);
        CHECK(!Hit, "straight walk is fine");
        GoalWatch V; Hit = false; double Y = 0, X = 0;
        for (float T = 0; T < 40.f; T += 1.5f) { if (T < 9) Y += 630; else X += 630; Hit |= V.Update(X, Y, 20000, 0, 1.5f, true, false); }
        CHECK(!Hit, "9 s sideways around a wall is fine");
    }
    { // Fighting or healing pauses the clock; standing at the goal clears it.
        GoalWatch W; bool Hit = false;
        for (int I = 0; I < 60; ++I) Hit |= W.Update(0, 0, 9000, 0, 1.5f, true, true);
        CHECK(!Hit, "busy bots are not stuck");
        for (int I = 0; I < 60; ++I) Hit |= W.Update(0, 0, 100, 0, 1.5f, false, false);
        CHECK(!Hit, "arrived bots are not stuck");
    }
    { // Changing its mind between two goals without leaving the spot is caught as well.
        GoalWatch W; bool Hit = false;
        for (int I = 0; I < 16; ++I) Hit |= W.Update(I % 2 ? 300 : 0, 0, I % 2 ? 9000 : -9000, 0, 1.5f, true, false);
        CHECK(Hit, "flip-flopping between goals");
    }
    { // Each failure goes wider and on the other side.
        GoalWatch W; int Seen = 0;
        for (int I = 0; I < 40 && Seen < 3; ++I) if (W.Update(0, 0, 20000, 0, 1.5f, true, false)) { ++Seen; CHECK(W.Fails == Seen, "failures add up"); }
        CHECK(Seen == 3, "keeps noticing");
        CHECK(DetourLength(1) < DetourLength(2) && DetourLength(4) == DetourLength(9), "wider each time, capped");
        CHECK(DetourSide(1) == -DetourSide(2), "other side");
    }
    { // Turning: speeds up, slows down, settles, small overshoot, same result at any frame rate.
        for (float Start : { 10.f, 90.f, 170.f, -170.f }) for (float DT : { 1.f / 60, 1.f / 30, .15f }) {
            Turn T; float Yaw = 0, First = 0, Peak = 0, Over = 0, Settled = -1; const float Sign = Start > 0 ? 1.f : -1.f;
            for (float Time = 0; Time < 2.f; Time += DT) {
                const float Before = Yaw; Yaw = StepYaw(T, Yaw, Start, DT); const float Speed = std::fabs(Yaw - Before) / DT;
                if (Time == 0) First = Speed; Peak = (std::max)(Peak, Speed); Over = (std::max)(Over, (Yaw - Start) * Sign);
                if (std::fabs(AngleGap(Yaw, Start)) < 2) { if (Settled < 0) Settled = Time; } else Settled = -1;
            }
            CHECK(Settled >= 0 && Settled < 1.f, "settles in under a second");
            CHECK(Peak <= MaxTurnRate + 1, "never faster than a player");
            CHECK(Over < 12.f, "overshoot stays small");
            if (DT < .02f && std::fabs(Start) > 60) CHECK(First < Peak * .5f, "starts slowly");
        }
        CHECK(std::fabs(AngleGap(170, -170) - 20) < .01f && std::fabs(AngleGap(-170, 170) + 20) < .01f, "shortest way round");
        Turn A, B; float X = 0, Y = 0; for (int I = 0; I < 12; ++I) X = StepYaw(A, X, 120, 1.f / 60); for (int I = 0; I < 2; ++I) Y = StepYaw(B, Y, 120, .1f);
        CHECK(std::fabs(X - Y) < 2.f, "independent of frame rate");
        Turn N; CHECK(std::isfinite(StepYaw(N, NAN, 30, .1f)), "bad input stays finite");
    }
    { // Storm: circle of 500 m closing to 200 m, starting in 60 s, closed at 120 s.
        Storm S; S.R0 = 50000; S.R1 = 20000; S.Start = 60; S.End = 120; S.Now = 0;
        CHECK(StormSlack(S, 1000, 0) > 1e8f, "inside the next circle: no hurry");
        const float A = StormArrival(S, 35000, 0); CHECK(std::fabs(A - 90) < .5f, "storm reaches the middle of the band half way");
        const float K = StormSlack(S, 35000, 0); CHECK(K > 60 && K < 90, "far from the goal but time for a medkit (old rule: none)");
        S.Now = 85; CHECK(StormSlack(S, 35000, 0) < 4, "storm close: leave now");
        S.Now = 95; CHECK(StormSlack(S, 35000, 0) == 0 && StormArrival(S, 35000, 0) == 0, "already in the storm");
        S.Now = 130; CHECK(StormSlack(S, 35000, 0) == 0, "circle closed, still outside");
        Storm N; N.R1 = 20000; N.Start = 60; N.End = 120; CHECK(StormSlack(N, 35000, 0) > 50, "no storm yet");
        S.Now = 0; float Last = 1e9f; bool Down = true; for (double X = 21000; X < 60000; X += 1000) { const float V = StormArrival(S, X, 0); Down &= V <= Last + .01f; Last = V; }
        CHECK(Down, "further out is never safer");
    }
    { // Targets.
        TargetView Near; Near.Distance = 800; Near.CloseVisible = true;
        TargetView Far; Far.Distance = 12000; Far.Shooter = true;
        TargetView Hidden; Hidden.Distance = 800;
        TargetView NearShooter = Near; NearShooter.Shooter = true; NearShooter.Distance = 1400;
        TargetView Down; Down.Distance = 300; Down.Downed = true;
        CHECK(TargetScore(Near) < TargetScore(Far), "opponent next to the bot before a distant shooter");
        CHECK(TargetScore(Far) < TargetScore(Hidden), "a shooter before someone behind a wall");
        CHECK(TargetScore(NearShooter) < TargetScore(Near), "close shooter first");
        CHECK(TargetScore(Far) < TargetScore(Down) && TargetScore(Hidden) < TargetScore(Down), "downed last");
        TargetView A = Near, C = Near; A.Current = true; A.Distance = 1000; C.Distance = 900;
        CHECK(TargetScore(A) < TargetScore(C), "no flicker between two close opponents");
    }
    { // shut in a room: noticed after 45 s, not while busy, not while travelling
        TrapWatch W; bool Out = false; float T = 0;
        for (; T < 60 && !Out; T += .5f) Out = W.Update(std::sin(T) * 200, 0, .5f, true, false);
        CHECK(Out && T > 40 && T < 50, "a bot shut in a room is noticed after about 45 s");
        float Again = 0; for (Out = false; Again < 30 && !Out; Again += .5f) Out = W.Update(0, 0, .5f, true, false);
        CHECK(Out && Again < 15, "and again soon if it is still there");
        TrapWatch Busy; Out = false; for (T = 0; T < 200; T += .5f) Out |= Busy.Update(0, 0, .5f, true, true);
        CHECK(!Out, "fighting or healing in place is not being shut in");
        TrapWatch Walk; Out = false; for (T = 0; T < 200; T += .5f) Out |= Walk.Update(T * 300, 0, .5f, true, false);
        CHECK(!Out, "a travelling bot is never moved");
        TrapWatch Home; Out = false; for (T = 0; T < 200; T += .5f) Out |= Home.Update(0, 0, .5f, false, false);
        CHECK(!Out, "a bot that is where it wants to be is never moved");
    }
    std::printf(Failures ? "%d FAILED\n" : "motion-test: all passed\n", Failures);
    return Failures ? 1 : 0;
}
