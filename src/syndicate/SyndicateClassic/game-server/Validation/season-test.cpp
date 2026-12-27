// Unit tests for the season families (Erbium/Private/SpectraBots/BotSeason.h).
// Build and run:  cl /EHsc /std:c++17 season-test.cpp && season-test.exe
#include "../Erbium/Erbium/Private/SpectraBots/BotSeason.h"
#include <cstdio>
using namespace SyndicateBotSeason;
static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, msg); ++Failures; } } while (0)

int main() {
    { // Builds that already worked keep exactly the family they had.
        for (double V : { 1.72, 1.8, 1.81, 1.82 }) CHECK(Early(V) && Legacy(V) && !TacticalUp(V), "early builds");
        for (double V : { 1.10, 1.11 }) CHECK(!Early(V) && Legacy(V), "1.10 and 1.11 are late Season 1");
        CHECK(Season2(2.5) && !Legacy(2.5) && !TacticalUp(2.5), "2.5");
        CHECK(Season3(3.5) && TacticalUp(3.5) && !Season5Up(3.5), "3.5");
        for (double V : { 4.0, 4.5 }) CHECK(Season4(V) && TacticalUp(V) && !Season5Up(V), "season 4");
        CHECK(Season5Up(5.10) && !Season6Up(5.10), "5.10");
        for (double V : { 6.20, 7.40, 8.50, 9.40, 10.31, 11.00, 12.50 }) CHECK(Season6Up(V) && Season5Up(V), "6 to 12");
        CHECK(!Chapter2Up(10.40) && Chapter2Up(11.0), "chapter 2 starts at 11.00");
        for (double V : { 1.10, 1.11, 3.5, 4.0, 4.5, 5.10 }) CHECK(Names(V) == NameKey::Keyed, "keyed names");
        CHECK(Names(2.5) == NameKey::Plain, "plain names");
        for (double V : { 1.72, 1.82, 6.20, 12.50 }) CHECK(Names(V) == NameKey::Probe, "names read back");
    }
    { // Every build has exactly one family, also the ones nobody listed.
        for (int I = 0; I <= 4000; ++I) { const double V = I / 100.;
            const int Families = int(Legacy(V)) + int(Season2(V)) + int(Season3(V)) + int(Season4(V)) + int(Season5Up(V));
            CHECK(Families == 1, "one family per build"); if (Families != 1) break; }
        CHECK(Season3(float(3.5f)) && Season2(float(2.42f)) && Is(float(1.72f), 1.72), "float versions work too");
        CHECK(!Early(1.9) && !Early(1.91) && Legacy(1.91), "1.9 is late Season 1");
        for (double V : { 13.40, 17.50, 19.10, 24.20, 28.0, 33.0 }) CHECK(Season6Up(V) && Chapter2Up(V), "recent builds");
    }
    { // Guns.
        CHECK(UsableGunName("WID_Assault_AutoHigh_Athena_SR_Ore_T03", 10.40), "scar");
        CHECK(!UsableGunName("WID_Assault_AutoHigh_SR_Ore_T03", 10.40), "Save the World gun refused");
        CHECK(UsableGunName("WID_Shotgun_CoreBurst_R", 19.10) && UsableGunName("WID_DMR_Heavy_VR", 24.20), "recent names");
        CHECK(!UsableGunName("WID_Launcher_Grappler_Athena", 7.40) && !UsableGunName("WID_Hook_Rifle_Harpoon_Athena", 12.0), "odd tools refused");
        CHECK(!UsableGunName("Athena_Medkit", 19.10), "not a gun");
        CHECK(UsableGunName("WID_Special_FiendHunter_Athena_VR_Ore_T03", 14.40), "Fortnitemares crossbow");
        CHECK(UsableGunName("WID_Figment_Launcher_Pumpkin_Athena_UC_Ore_T03", 14.40), "Fortnitemares pumpkin launcher");
        CHECK(!UsableGunName("WID_Special_FiendHunter_Athena_VR_Ore_T03", 13.40) && !UsableGunName("WID_Figment_Launcher_Pumpkin_Athena_UC_Ore_T03", 15.10), "Fortnitemares guns gated to 14.40-14.60");
    }
    { // Towns.
        CHECK(PoiName("Athena_POI_City_001") == "Athena_POI_City_001" && PoiName("Apollo_POI_Harbor") == "Athena_POI_Harbor", "named levels");
        CHECK(PoiName("Artemis_POI_Tilted") == "Athena_POI_Tilted", "chapter 3");
        CHECK(PoiName("PersistentLevel").empty() && PoiName("_POI_X").empty() && PoiName("Some_Long_Prefix_POI_X").empty(), "other levels");
        std::vector<Spot> C; const double At[5][3] = { { 0, 0, 20 }, { 50000, 0, 12 }, { 0, 60000, 8 }, { -70000, -20000, 6 }, { 90000, 90000, 2 } };
        for (auto& T : At) for (int I = 0; I < int(T[2]); ++I) C.push_back({ T[0] + (I % 5) * 900, T[1] + (I / 5) * 900, 100, 1 });
        auto Towns = TownsFromChests(C);
        CHECK(Towns.size() == 4, "four towns, two lonely chests are not one");
        CHECK(!Towns.empty() && Towns[0].Chests == 20 && std::hypot(Towns[0].X - 1800, Towns[0].Y - 1350) < 10, "biggest first, centred");
        CHECK(TownsFromChests({}).empty(), "no chests, no towns");
    }
    std::printf(Failures ? "%d FAILED\n" : "season-test: all passed\n", Failures);
    return Failures ? 1 : 0;
}
