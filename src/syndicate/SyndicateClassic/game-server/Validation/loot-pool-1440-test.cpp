// Unit tests for the Chapter 2 Season 4 (14.40-14.60) loot pool allowlist
// (Erbium/FortniteGame/Public/Syndicate1440LootPool.h).
// Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 loot-pool-1440-test.cpp /Feloot-pool-1440-test.exe && loot-pool-1440-test.exe
#include "../Erbium/FortniteGame/Public/Syndicate1440LootPool.h"
#include <cstdio>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, msg); ++Failures; } } while (0)

int main() {
    // Patch guard: all Chapter 2 Season 4 builds (14.40 through 14.60), but no other season.
    CHECK(SyndicateIs1440Patch(14.40f), "14.40 is in patch window");
    CHECK(SyndicateIs1440Patch(14.50f), "14.50 is in patch window");
    CHECK(SyndicateIs1440Patch(14.60f), "14.60 is in patch window");
    CHECK(!SyndicateIs1440Patch(14.30f), "14.30 not in patch window");
    CHECK(!SyndicateIs1440Patch(15.00f), "15.00 not in patch window");

    // Full standard 14.40 pool from the wiki Loot Pool page.
    const char* Allowed[] = {
        "WID_Assault_Auto_Athena_C_Ore_T03",
        "WID_Assault_Auto_Athena_UC_Ore_T03",
        "WID_Assault_Auto_Athena_R_Ore_T03",
        "WID_Assault_Auto_Athena_VR_Ore_T03",
        "WID_Assault_Auto_Athena_SR_Ore_T03",
        "WID_Assault_AutoHigh_Athena_VR_Ore_T03",
        "WID_Assault_AutoHigh_Athena_SR_Ore_T03",
        "WID_Assault_SemiAuto_Athena_UC_Ore_T03",
        "WID_Assault_SemiAuto_Athena_R_Ore_T03",
        "WID_Assault_SemiAuto_Athena_VR_Ore_T03",
        "WID_Assault_SemiAuto_Athena_SR_Ore_T03",
        "WID_Assault_LMGSAW_Athena_R_Ore_T03",
        "WID_Assault_LMGSAW_Athena_VR_Ore_T03",
        "WID_Shotgun_Standard_Athena_UC_Ore_T03",
        "WID_Shotgun_Standard_Athena_R_Ore_T03",
        "WID_Shotgun_Standard_Athena_SR_Ore_T03",
        "WID_Shotgun_Combat_Athena_R_Ore_T03",
        "WID_Shotgun_Combat_Athena_VR_Ore_T03",
        "WID_Shotgun_Combat_Athena_SR_Ore_T03",
        "WID_Pistol_Scavenger_Athena_C_Ore_T03",
        "WID_Pistol_Scavenger_Athena_UC_Ore_T03",
        "WID_Pistol_Scavenger_Athena_R_Ore_T03",
        "WID_Pistol_Scavenger_Athena_VR_Ore_T03",
        "WID_Pistol_Scavenger_Athena_SR_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_UC_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_R_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_VR_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_SR_Ore_T03",
        "WID_Pistol_SemiAuto_Athena_C_Ore_T03",
        "WID_Pistol_SemiAuto_Athena_UC_Ore_T03",
        "WID_Pistol_SemiAuto_Athena_R_Ore_T03",
        "WID_Pistol_SixShooter_Athena_VR_Ore_T03",
        "WID_Pistol_SixShooter_Athena_SR_Ore_T03",
        "WID_Sniper_BoltAction_Scope_Athena_R_Ore_T03",
        "WID_Sniper_BoltAction_Scope_Athena_VR_Ore_T03",
        "WID_Sniper_BoltAction_Scope_Athena_SR_Ore_T03",
        "WID_Athena_FloppingRabbit",
        "WID_Athena_FloppingRabbit_HighTier",
        "WID_Athena_AppleSun",
        "WID_Athena_HappyGhost",
        "AGID_Lotus_Mustache",
        "Athena_Grenade",
        "Athena_Bandage",
        "Athena_Medkit",
        "Athena_Shields",
        "Athena_ShieldSmall",
        "Athena_DanceGrenade",
        "Athena_ShockGrenade",
        "Athena_TowerGrenade",
        "Athena_ChillBronco",
        "TID_Context_BouncePad_Athena",
        "TID_Context_FrostedTips_Athena",
        "TID_Floor_FrostedTips_Athena",
        "AGID_Athena_Keycard_Tomato",
        "WID_HighTower_Tomato_Repulsors",
        "WID_HighTower_Wasabi_Claws_CoreBR",
    };
    for (const char* Name : Allowed) {
        CHECK(Syndicate1440LootPoolItem(Name), Name);
        CHECK(Syndicate1440LootAllowed(Name), Name);
    }

    // Vaulted / Chapter 1 / STW items that must not roll or be carried in 14.40.
    const char* Rejected[] = {
        // Vaulted 14.20 (Scoped AR), 14.40 (Charge Shotgun, Rocket Launcher).
        "WID_Assault_Surgical_Athena_C_Ore_T03",
        "WID_Assault_Surgical_Athena_R_Ore_T03",
        "WID_Shotgun_SlugFire_Athena_SR_Ore_T03",
        "WID_Launcher_Rocket_Athena_R_Ore_T03",
        "WID_Launcher_Rocket_Athena_SR_Ore_T03",
        // Old traps / STW traps.
        "TID_Floor_Player_Jump_Pad_Athena",
        "TID_Floor_Player_Jump_Pad_Free_Direction_Athena",
        "TID_Floor_Player_Launch_Pad_Athena",
        "TID_Floor_Spikes_Athena_R_T03",
        "TID_Floor_Player_Campfire_Athena",
        "TID_ContextTrap_Athena",
        // Other Chapter 1 items that must not leak into 14.40.
        "WID_Shotgun_Tactical_Athena_R_Ore_T03",
        "WID_Shotgun_Heavy_Athena_R_Ore_T03",
        "WID_Assault_SCAR_Athena_SR_Ore_T03",
        "WID_Assault_Pulse_Athena_R_Ore_T03",
        "WID_Pistol_HandCannon_Athena_R_Ore_T03",
        "WID_Hook_Gun_R_Ore_T03",
        "Athena_Rift_Item",
        "Athena_KnockGrenade",
        "Athena_GasGrenade",
    };
    for (const char* Name : Rejected) {
        CHECK(!Syndicate1440LootPoolItem(Name), Name);
        CHECK(!Syndicate1440LootAllowed(Name), Name);
    }

    // Vaulted/old items are also blocked from special POI/event tables; event-only 14.40 items are not.
    for (const char* Name : { "WID_Assault_Surgical_Athena_R_Ore_T03", "WID_Shotgun_SlugFire_Athena_SR_Ore_T03",
                               "WID_Launcher_Rocket_Athena_R_Ore_T03", "TID_Floor_Player_Launch_Pad_Athena",
                               "TID_Floor_Player_Jump_Pad_Athena", "TID_Floor_Spikes_Athena_R_T03",
                               "TID_Floor_Player_Campfire_Athena", "Athena_PurpleStuff" })
        CHECK(Syndicate1440VaultedItem(Name), Name);
    CHECK(!Syndicate1440VaultedItem("WID_Special_FiendHunter_Athena_VR_Ore_T03"), "event Fiend Hunter stays allowed from event tables");
    CHECK(!Syndicate1440VaultedItem("WID_Shotgun_Combat_Athena_R_Ore_T03"), "normal 14.40 shotgun is not vaulted");

    // Non-item loot table entries (ammo, resources) are untouched by the item allowlist.
    CHECK(Syndicate1440LootAllowed("AthenaAmmoDataBulletsLight"), "light ammo untouched");
    CHECK(Syndicate1440LootAllowed("AthenaAmmoDataShells"), "shells ammo untouched");
    CHECK(Syndicate1440LootAllowed("AmmoDataRockets"), "rockets ammo untouched");
    CHECK(Syndicate1440LootAllowed("WoodItemData"), "wood untouched");
    CHECK(Syndicate1440LootAllowed("StoneItemData"), "stone untouched");
    CHECK(Syndicate1440LootAllowed("MetalItemData"), "metal untouched");

    // Only standard chest/floor/supply/llama groups get the allowlist; special POI tables stay intact.
    for (const char* Group : { "Loot_AthenaTreasure", "Loot_AthenaTreasure_Red", "Loot_AthenaFloorLoot",
                               "Loot_AthenaFloorLoot_Warmup", "Loot_AthenaSupplyDrop", "Loot_AthenaLlama" })
        CHECK(Syndicate1440StandardLootGroup(Group), Group);
    for (const char* Group : { "Loot_AthenaTreasure_Stark", "Loot_AthenaAmmoLarge", "Loot_AthenaBoss" })
        CHECK(!Syndicate1440StandardLootGroup(Group), Group);

    if (Failures == 0)
        std::printf("loot-pool-1440-test: PASS\n");
    else
        std::printf("loot-pool-1440-test: %d failure(s)\n", Failures);
    return Failures ? 1 : 0;
}
