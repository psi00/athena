#pragma once
// Which Fortnite build is this, for the bots? Pure logic, no engine types (tested by Validation/season-test.cpp).
// Every build belongs to a family, so no version is refused: a build nobody listed behaves like its neighbours.
// Features the build lacks are detected at run time (Has...(), GetFunction, FindClass), not from its number.
//   Pre-season / Season 1 numbers do not sort as decimals: 1.7.2 is 1.72, but the later 1.10 and 1.11 are 1.1x.
#include <algorithm>
#include <cmath>
#include <string>
#include <vector>

namespace SyndicateBotSeason {
constexpr double Eps = 1e-4;
inline bool Is(double V, double Exact) { return std::fabs(V - Exact) < Eps; }
inline bool From(double V, double Min) { return V > Min - Eps; }

inline bool LateSeason1(double V) { return (From(V, 1.05) && !From(V, 1.2)) || (From(V, 1.9) && !From(V, 2.)); }
inline bool Legacy(double V) { return !From(V, 2.); }                       // pre-season and Season 1
inline bool Early(double V) { return Legacy(V) && !LateSeason1(V); }        // 1.0 to 1.8.x, and unknown builds
inline bool Season2(double V) { return From(V, 2.) && !From(V, 3.); }
inline bool Season3(double V) { return From(V, 3.) && !From(V, 4.); }
inline bool Season4(double V) { return From(V, 4.) && !From(V, 5.); }
inline bool Season5Up(double V) { return From(V, 5.); }
inline bool Season6Up(double V) { return From(V, 6.); }                     // no upper limit
inline bool Chapter2Up(double V) { return From(V, 11.); }
inline bool TacticalUp(double V) { return From(V, 3.); }

// How player names are stored: known to be keyed, known to be plain, or to be tried and read back.
enum class NameKey { Keyed, Plain, Probe };
inline NameKey Names(double V) {
    if (Is(V, 1.10) || Is(V, 1.11) || Is(V, 3.5) || Season4(V) || Is(V, 5.10)) return NameKey::Keyed;
    return Is(V, 2.5) ? NameKey::Plain : NameKey::Probe;
}

// Guns the bots can aim, by asset name. From 13.00 on the names no longer always contain "Athena".
inline bool UsableGunName(const std::string& N, double V) {
    const auto Has = [&](const char* T) { return N.find(T) != std::string::npos; };
    if (!From(V, 13.) && !Has("Athena")) return false;
    for (auto Odd : { "Grappl", "Boom", "Balloon", "Zipline", "Rift", "Portafort", "Bush", "Chiller", "Port-a", "Flint", "Infinity", "Drum",
                      "Harpoon", "Proximity", "Sticky", "Quad", "Stink", "Clinger" }) if (Has(Odd)) return false;
    for (auto Kind : { "Assault", "Shotgun", "SMG", "Pistol", "Sniper", "Rifle", "Minigun", "LMG" }) if (Has(Kind)) return true;
    if (From(V, 14.40) && !From(V, 15.00))
        for (auto Kind : { "FiendHunter", "Pumpkin" }) if (Has(Kind)) return true; // Fortnitemares 14.40-14.60
    if (From(V, 13.)) for (auto Kind : { "DMR", "Revolver", "Carbine" }) if (Has(Kind)) return true;
    return false;
}

// "Athena_POI_X" (Chapter 1), "Apollo_POI_X" (Chapter 2), "Artemis_POI_X" (Chapter 3)...: one spelling for all.
inline std::string PoiName(const std::string& Level) {
    const auto At = Level.find("_POI_");
    if (At == std::string::npos || At == 0 || At > 12) return {};
    for (size_t I = 0; I < At; ++I) if (!((Level[I] >= 'A' && Level[I] <= 'Z') || (Level[I] >= 'a' && Level[I] <= 'z'))) return {};
    return "Athena_POI_" + Level.substr(At + 5);
}

// Maps without named levels: a town is simply a place with many chests.
struct Spot { double X = 0, Y = 0, Z = 0; int Chests = 0; };
inline std::vector<Spot> TownsFromChests(std::vector<Spot> Chests, double Radius = 7000., int Min = 4, size_t Max = 30) {
    std::vector<Spot> Towns;
    const auto Near = [&](const Spot& A, const Spot& B) { return std::hypot(A.X - B.X, A.Y - B.Y) < Radius; };
    std::vector<int> Count(Chests.size(), 0);
    for (size_t I = 0; I < Chests.size(); ++I) for (auto& C : Chests) if (Near(Chests[I], C)) ++Count[I];
    while (Towns.size() < Max && !Chests.empty()) {
        const size_t Best = size_t(std::max_element(Count.begin(), Count.end()) - Count.begin());
        if (Count[Best] < Min) break;
        const Spot Core = Chests[Best]; Spot Town; std::vector<Spot> Taken, Left; std::vector<int> LeftCount;
        for (size_t I = 0; I < Chests.size(); ++I) {
            if (Near(Core, Chests[I])) { Taken.push_back(Chests[I]); Town.X += Chests[I].X; Town.Y += Chests[I].Y; Town.Z += Chests[I].Z; ++Town.Chests; }
            else { Left.push_back(Chests[I]); LeftCount.push_back(Count[I]); }
        }
        Town.X /= Town.Chests; Town.Y /= Town.Chests; Town.Z /= Town.Chests; Towns.push_back(Town);
        for (size_t I = 0; I < Left.size(); ++I) for (auto& T : Taken) if (Near(Left[I], T)) --LeftCount[I];
        Chests.swap(Left); Count.swap(LeftCount);
    }
    return Towns;
}
} // namespace SyndicateBotSeason
