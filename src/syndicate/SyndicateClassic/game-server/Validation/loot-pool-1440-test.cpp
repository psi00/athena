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
        "WID_Shotgun_Standard_Athena_Common",
        "WID_Shotgun_Standard_Athena_UC_Ore_T03",
        "WID_Shotgun_Standard_Athena_R_Ore_T03",
        "WID_Shotgun_Standard_Athena_VR_Ore_T03",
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
    };
    for (const char* Name : Allowed) {
        CHECK(Syndicate1440LootPoolItem(Name), Name);
        CHECK(Syndicate1440LootAllowed(Name), Name);
    }

    // Vaulted / Chapter 1 / STW items that must not roll or be carried in 14.40.
    // Asset IDs are the real paths used elsewhere in the repo (LateGame.cpp / SyndicateSeason4Weapons.h).
    const char* Rejected[] = {
        // Vaulted 14.20 (Scoped AR), 14.40 (Charge Shotgun, Rocket Launcher), Heavy Shotgun.
        "WID_Assault_Surgical_Athena_C_Ore_T03",
        "WID_Assault_Surgical_Athena_R_Ore_T03",
        "WID_Shotgun_Charge_Athena_R_Ore_T03",
        "WID_Shotgun_Charge_Athena_SR_Ore_T03",
        "WID_Shotgun_SlugFire_Athena_VR",
        "WID_Shotgun_SlugFire_Athena_SR",
        "WID_Launcher_Rocket_Athena_R_Ore_T03",
        "WID_Launcher_Rocket_Athena_SR_Ore_T03",
        // Old traps / STW traps.
        "TID_Floor_Player_Jump_Pad_Athena",
        "TID_Floor_Player_Jump_Pad_Free_Direction_Athena",
        "TID_Floor_Player_Launch_Pad_Athena",
        "TID_Floor_Spikes_Athena_R_T03",
        "TID_Floor_Player_Campfire_Athena",
        "TID_ContextTrap_Athena",
        // Real Chapter 1 / vaulted weapons that must not leak into 14.40.
        "WID_Shotgun_SemiAuto_Athena_R_Ore_T03",
        // Uncurated rarity variants of allowed families must fail closed.
        "WID_Pistol_SemiAuto_Athena_VR_Ore_T03",
        "WID_Pistol_SemiAuto_Athena_SR_Ore_T03",
        "WID_Assault_LMGSAW_Athena_SR_Ore_T03",
        "WID_Shotgun_Combat_Athena_C_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_C_Ore_T02",
        "WID_Assault_SemiAuto_Athena_C_Ore_T03",
        "WID_Sniper_NoScope_Athena_R_Ore_T03",
        "WID_Sniper_Standard_Scope_Athena_VR_Ore_T03",
        "WID_Pistol_HandCannon_Athena_VR_Ore_T03",
        "WID_Launcher_Grenade_Athena_R_Ore_T03",
        "WID_DualPistol_SemiAuto_Athena_VR_Ore_T03",
        "WID_Hook_Gun_R_Ore_T03",
        "WID_RC_Rocket_Athena_SR_T03",
        "Athena_Rift_Item",
        "Athena_KnockGrenade",
        "Athena_GasGrenade",
    };
    for (const char* Name : Rejected) {
        CHECK(!Syndicate1440LootPoolItem(Name), Name);
        CHECK(!Syndicate1440LootAllowed(Name), Name);
    }

    // Vaulted/old items are also blocked from special POI/event tables; event-only 14.40 items are not.
    for (const char* Name : { "WID_Assault_Surgical_Athena_R_Ore_T03", "WID_Shotgun_Charge_Athena_R_Ore_T03",
                               "WID_Shotgun_SlugFire_Athena_SR",
                               "WID_Shotgun_SemiAuto_Athena_R_Ore_T03", "WID_Sniper_NoScope_Athena_R_Ore_T03",
                               "WID_Sniper_Standard_Scope_Athena_VR_Ore_T03",
                               "WID_Pistol_HandCannon_Athena_VR_Ore_T03", "WID_Launcher_Grenade_Athena_R_Ore_T03",
                               "WID_DualPistol_SemiAuto_Athena_VR_Ore_T03", "WID_Launcher_Rocket_Athena_R_Ore_T03",
                               "TID_Floor_Player_Launch_Pad_Athena", "TID_Floor_Player_Jump_Pad_Athena",
                               "TID_Floor_Spikes_Athena_R_T03", "TID_Floor_Player_Campfire_Athena",
                               "WID_Hook_Gun_R_Ore_T03", "WID_RC_Rocket_Athena_SR_T03",
                               "Athena_PurpleStuff", "Athena_PurpleStuff_HighTier", "Athena_Rift_Item",
                               "Athena_Rift_Item_HighTier", "Athena_KnockGrenade", "Athena_KnockGrenade_HighTier",
                               "Athena_GasGrenade", "Athena_GasGrenade_HighTier" })
        CHECK(Syndicate1440VaultedItem(Name), Name);

    // Other item ID families must not bypass the standard allowlist.
    CHECK(!Syndicate1440LootAllowed("BID_TestItem"), "BID item prefix restricted");
    CHECK(!Syndicate1440LootAllowed("SID_TestItem"), "SID item prefix restricted");

    // Event/boss items stay out of the standard pool, but event tables can still drop them.
    for (const char* Name : { "WID_HighTower_Tomato_Repulsors", "WID_HighTower_Wasabi_Claws_CoreBR",
                               "AGID_Athena_Keycard_Tomato", "WID_Special_FiendHunter_Athena_VR_Ore_T03",
                               "WID_Figment_Launcher_Pumpkin_Athena_UC_Ore_T03", "WID_VampireStake_Shotgun_R",
                               "WID_Athena_WitchBroom" }) {
        CHECK(!Syndicate1440LootPoolItem(Name), Name);
        CHECK(!Syndicate1440LootAllowed(Name), Name);
        CHECK(!Syndicate1440VaultedItem(Name), "event item not globally vaulted");
        CHECK(Syndicate1440EventItem(Name), "event item classified as event-only");
    }
    CHECK(!Syndicate1440BotLootItem("WID_HighTower_Tomato_Repulsors"), "boss mythic stays out of bot pool");
    CHECK(!Syndicate1440BotLootItem("AGID_Athena_Keycard_Tomato"), "keycard stays out of bot pool");
    CHECK(Syndicate1440BotLootItem("WID_Special_FiendHunter_Athena_VR_Ore_T03"), "event crossbow usable by bots");
    CHECK(Syndicate1440BotLootItem("WID_Figment_Launcher_Pumpkin_Athena_UC_Ore_T03"), "event pumpkin launcher usable by bots");
    CHECK(Syndicate1440BotLootItem("WID_VampireStake_Shotgun_R"), "event wood stake shotgun usable by bots");
    CHECK(Syndicate1440BotLootItem("WID_Shotgun_Combat_Athena_R_Ore_T03"), "standard 14.40 gun usable by bots");

    // Special POI/event groups use a positive filter: pool + event items + non-item rows.
    CHECK(Syndicate1440SpecialGroupAllowed("WID_Shotgun_Combat_Athena_R_Ore_T03"), "pool item allowed in special group");
    CHECK(Syndicate1440SpecialGroupAllowed("WID_HighTower_Tomato_Repulsors"), "event item allowed in special group");
    CHECK(Syndicate1440SpecialGroupAllowed("AthenaAmmoDataShells"), "ammo allowed in special group");
    CHECK(!Syndicate1440SpecialGroupAllowed("WID_Pistol_AutoHeavy_Athena_R_Ore_T03"), "unlisted old item blocked in special group");
    CHECK(!Syndicate1440SpecialGroupAllowed("WID_Shotgun_SemiAuto_Athena_R_Ore_T03"), "vaulted tactical shotgun blocked in special group");
    CHECK(!Syndicate1440VaultedItem("WID_Shotgun_Combat_Athena_R_Ore_T03"), "normal 14.40 shotgun is not vaulted");
    CHECK(Syndicate1440LootRowAllowed("WID_Shotgun_Combat_Athena_R_Ore_T03", true), "standard row keeps pool item");
    CHECK(!Syndicate1440LootRowAllowed("WID_Pistol_AutoHeavy_Athena_R_Ore_T03", true), "standard row drops old item");
    CHECK(!Syndicate1440LootRowAllowed("WID_Pistol_SemiAuto_Athena_SR_Ore_T03", true), "standard row drops uncurated rarity");
    CHECK(!Syndicate1440BotLootItem("WID_Pistol_SemiAuto_Athena_SR_Ore_T03"), "uncurated rarity stays out of bot pool");
    CHECK(!Syndicate1440BotLootItem("WID_Shotgun_Combat_Athena_C_Ore_T03"), "uncurated combat rarity stays out of bot pool");
    CHECK(!Syndicate1440SpecialGroupAllowed("WID_Shotgun_Charge_Athena_R_Ore_T03"), "special filter directly rejects vaulted item");
    CHECK(!Syndicate1440LootRowAllowed("WID_Shotgun_Charge_Athena_R_Ore_T03", false), "special row drops vaulted item");
    CHECK(Syndicate1440LootRowAllowed("WID_HighTower_Tomato_Repulsors", false), "special row keeps event item");
    CHECK(Syndicate1440KnownSpecialLootGroup("Loot_AthenaTreasure_Stark"), "Stark group is known special");
    CHECK(!Syndicate1440KnownSpecialLootGroup("Loot_AthenaWeirdNewGroup"), "unknown group is not special");

    // Non-item loot table entries (ammo, resources) are untouched by the item allowlist.
    CHECK(Syndicate1440LootAllowed("AthenaAmmoDataBulletsLight"), "light ammo untouched");
    CHECK(Syndicate1440LootAllowed("AthenaAmmoDataShells"), "shells ammo untouched");
    CHECK(Syndicate1440LootAllowed("AmmoDataRockets"), "rockets ammo untouched");
    CHECK(Syndicate1440LootAllowed("WoodItemData"), "wood untouched");
    CHECK(Syndicate1440LootAllowed("StoneItemData"), "stone untouched");
    CHECK(Syndicate1440LootAllowed("MetalItemData"), "metal untouched");

    // Only standard chest/floor/supply/llama groups get the allowlist; special POI tables stay intact.
    for (const char* Group : { "Loot_AthenaTreasure", "Loot_AthenaTreasure_Red", "Loot_AthenaTreasure_Blue",
                               "Loot_AthenaTreasure_White", "Loot_AthenaTreasure_Yellow",
                               "Loot_AthenaFloorLoot", "Loot_AthenaFloorLoot_Warmup",
                               "Loot_AthenaSupplyDrop", "Loot_AthenaLlama" })
        CHECK(Syndicate1440StandardLootGroup(Group), Group);
    for (const char* Group : { "Loot_AthenaTreasure_Stark", "Loot_AthenaAmmoLarge", "Loot_AthenaBoss" })
        CHECK(!Syndicate1440StandardLootGroup(Group), Group);

    if (Failures == 0)
        std::printf("loot-pool-1440-test: PASS\n");
    else
        std::printf("loot-pool-1440-test: %d failure(s)\n", Failures);
    return Failures ? 1 : 0;
}
