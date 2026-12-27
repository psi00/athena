#pragma once
#include <string_view>

// Chapter 2: Season 4 (14.40 - 14.60) Battle Royale loot pool.
// Source: https://fortnite.weirdgloop.org/w/Chapter_2:_Season_4#Update_v14.40
// (the season's Loot Pool page plus the v14.40 patch notes: Charge Shotgun and Rocket Launcher
// vaulted; Fortnitemares added the Fiend Hunter Crossbow (Ghostly GHOST Henchmen at The Ruins only)
// and the Pumpkin Launcher (event/Rocket Launcher reskin). Those event weapons stay out of this
// standard-pool allowlist and are allowed through the positive special-group filter).
// Used for all Chapter 2 Season 4 builds (14.40 through 14.60): chest/floor/supply/llama rolls and
// bot loadouts must stay inside this pool, so old traps (Launch Pad, Jump Pad, Retractable Floor
// Spikes), vaulted Chapter 1 weapons and the vaulted Charge Shotgun / Rocket Launcher are never
// rolled or carried.
inline bool SyndicateIs1440Patch(float Version)
{
    return Version >= 14.40f && Version < 15.00f;
}

// Exact item IDs (including rarity), not prefixes: uncurated rarity variants of the same
// weapon family must not leak into standard rolls or bot pools, even if a vaulted/weight-0 row exists.
inline constexpr std::string_view Syndicate1440LootPoolItems[] = {
        // Assault Rifle (Common - Legendary), Assault Rifle high tier (Epic - Legendary)
        "WID_Assault_Auto_Athena_C_Ore_T03", "WID_Assault_Auto_Athena_UC_Ore_T03",
        "WID_Assault_Auto_Athena_R_Ore_T03", "WID_Assault_Auto_Athena_VR_Ore_T03",
        "WID_Assault_Auto_Athena_SR_Ore_T03", "WID_Assault_AutoHigh_Athena_VR_Ore_T03",
        "WID_Assault_AutoHigh_Athena_SR_Ore_T03",
        // Burst Assault Rifle (Uncommon - Legendary)
        "WID_Assault_SemiAuto_Athena_UC_Ore_T03", "WID_Assault_SemiAuto_Athena_R_Ore_T03",
        "WID_Assault_SemiAuto_Athena_VR_Ore_T03", "WID_Assault_SemiAuto_Athena_SR_Ore_T03",
        // Light Machine Gun (Rare - Epic)
        "WID_Assault_LMGSAW_Athena_R_Ore_T03", "WID_Assault_LMGSAW_Athena_VR_Ore_T03",
        // Pump Shotgun (Common - Legendary), Combat Shotgun (Rare - Legendary)
        // Both Common Pump IDs appear in 14.40 tables/dumps: allow both so the Common Pump never vanishes.
        "WID_Shotgun_Standard_Athena_Common", "WID_Shotgun_Standard_Athena_C_Ore_T03",
        "WID_Shotgun_Standard_Athena_UC_Ore_T03",
        "WID_Shotgun_Standard_Athena_R_Ore_T03", "WID_Shotgun_Standard_Athena_VR_Ore_T03",
        "WID_Shotgun_Standard_Athena_SR_Ore_T03", "WID_Shotgun_Combat_Athena_R_Ore_T03",
        "WID_Shotgun_Combat_Athena_VR_Ore_T03", "WID_Shotgun_Combat_Athena_SR_Ore_T03",
        // Tactical Submachine Gun (Common - Legendary), Suppressed Submachine Gun (Uncommon - Legendary)
        "WID_Pistol_Scavenger_Athena_C_Ore_T03", "WID_Pistol_Scavenger_Athena_UC_Ore_T03",
        "WID_Pistol_Scavenger_Athena_R_Ore_T03", "WID_Pistol_Scavenger_Athena_VR_Ore_T03",
        "WID_Pistol_Scavenger_Athena_SR_Ore_T03", "WID_Pistol_AutoHeavySuppressed_Athena_UC_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_R_Ore_T03", "WID_Pistol_AutoHeavySuppressed_Athena_VR_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_SR_Ore_T03",
        // Pistol (Common - Rare), Revolver (Epic - Legendary)
        "WID_Pistol_SemiAuto_Athena_C_Ore_T03", "WID_Pistol_SemiAuto_Athena_UC_Ore_T03",
        "WID_Pistol_SemiAuto_Athena_R_Ore_T03", "WID_Pistol_SixShooter_Athena_VR_Ore_T03",
        "WID_Pistol_SixShooter_Athena_SR_Ore_T03",
        // Bolt-Action Sniper Rifle (Rare - Legendary)
        "WID_Sniper_BoltAction_Scope_Athena_R_Ore_T03", "WID_Sniper_BoltAction_Scope_Athena_VR_Ore_T03",
        "WID_Sniper_BoltAction_Scope_Athena_SR_Ore_T03",
        // Utility and healing items
        "WID_Athena_FloppingRabbit", "WID_Athena_FloppingRabbit_HighTier",
        "WID_Athena_AppleSun", "WID_Athena_HappyGhost", "AGID_Lotus_Mustache",
        "Athena_Grenade", "Athena_Bandage", "Athena_Medkit", "Athena_Shields",
        "Athena_ShieldSmall", "Athena_DanceGrenade", "Athena_ShockGrenade",
        "Athena_TowerGrenade", "Athena_ChillBronco",
        // Traps
        "TID_Context_BouncePad_Athena", "TID_Context_FrostedTips_Athena",
        "TID_Floor_FrostedTips_Athena",
};

// Event/boss-only items (WID_HighTower_* mythics, AGID_Athena_Keycard_*, Fortnitemares
// WID_Special_FiendHunter_*, WID_Figment_Launcher_Pumpkin_*) are deliberately not in this
// standard-pool list: special POI/event groups allow them via Syndicate1440EventItem().
inline bool Syndicate1440LootPoolItem(std::string_view Name)
{
    for (auto Exact : Syndicate1440LootPoolItems)
        if (Name == Exact)
            return true;
    return false;
}

// Loot tables also hold ammo, resources and other non-item entries. Only the item families above
// are restricted; world items such as AthenaAmmoData*, WoodItemData, etc. stay untouched.
// Assumption: any item-definition prefix not listed here is treated as a non-item row and passes
// through; add new item families here if a future build introduces them into loot tables.
inline bool Syndicate1440LootType(std::string_view Name)
{
    return Name.rfind("WID_", 0) == 0 || Name.rfind("TID_", 0) == 0
        || Name.rfind("AGID_", 0) == 0 || Name.rfind("Athena_", 0) == 0
        || Name.rfind("BID_", 0) == 0 || Name.rfind("SID_", 0) == 0
        || Name.rfind("GID_", 0) == 0 || Name.rfind("RID_", 0) == 0
        || Name.rfind("NID_", 0) == 0 || Name.rfind("CID_", 0) == 0
        || Name.rfind("EID_", 0) == 0;
}

inline bool Syndicate1440VaultedItem(std::string_view Name);

inline bool Syndicate1440LootAllowed(std::string_view Name)
{
    return !Syndicate1440VaultedItem(Name) && (!Syndicate1440LootType(Name) || Syndicate1440LootPoolItem(Name));
}

// Event/boss-only 14.40 items live in their own event/POI tables, not the standard pool.
inline bool Syndicate1440EventItem(std::string_view Name)
{
    return Name.rfind("WID_HighTower_", 0) == 0
        || Name.rfind("AGID_Athena_Keycard_", 0) == 0
        || Name.rfind("WID_Special_FiendHunter_", 0) == 0
        || Name.rfind("WID_Figment_Launcher_Pumpkin_", 0) == 0
        || Name.rfind("WID_Athena_WitchBroom", 0) == 0
        || Name.rfind("WID_VampireStake_", 0) == 0
        || Name.find("Candy") != std::string_view::npos
        || Name.find("JellyBeans") != std::string_view::npos
        || Name.find("Taffy") != std::string_view::npos;
}

// Bots should be able to use event-only weapons they find (Fiend Hunter Crossbow, Pumpkin
// Launcher, Wood Stake Shotgun), but boss mythics/keycards stay out of their normal gun pool.
inline bool Syndicate1440BotLootItem(std::string_view Name)
{
    return Syndicate1440LootPoolItem(Name)
        || Name.rfind("WID_Special_FiendHunter_", 0) == 0
        || Name.rfind("WID_Figment_Launcher_Pumpkin_", 0) == 0
        || Name.rfind("WID_VampireStake_", 0) == 0;
}

// Special POI/event groups are still positive-filtered: standard pool items, explicit event/boss
// items, and non-item table entries (ammo/resources) only. Anything else is rejected and logged
// by SetupLDSForPackage so missing event item names are visible in live runs.
inline bool Syndicate1440SpecialGroupAllowed(std::string_view Name)
{
    return !Syndicate1440VaultedItem(Name)
        && (!Syndicate1440LootType(Name) || Syndicate1440LootPoolItem(Name) || Syndicate1440EventItem(Name));
}

// Vaulted / old-Chapter items that must never roll in Chapter 2 Season 4, even from special POI or
// event tier groups that keep their own tables (e.g. Stark/Doom chests). Event-only 14.40 items
// such as the Fiend Hunter Crossbow and Pumpkin Launcher are not listed here and stay available
// through their own tables.
inline bool Syndicate1440VaultedItem(std::string_view Name)
{
    return Name.rfind("WID_Assault_Surgical_", 0) == 0       // Scoped Assault Rifle (vaulted 14.20)
        || Name.rfind("WID_Shotgun_Charge_", 0) == 0        // Charge Shotgun (vaulted 14.40)
        || Name.rfind("WID_Shotgun_SlugFire_", 0) == 0      // Heavy Shotgun (vaulted)
        || Name.rfind("WID_Shotgun_SemiAuto_Athena_", 0) == 0 // Tactical Shotgun (vaulted C2S4)
        || Name.rfind("WID_Launcher_Rocket_", 0) == 0       // Rocket Launcher (vaulted 14.40)
        || Name.rfind("WID_Launcher_Grenade_Athena_", 0) == 0 // Grenade Launcher (Chapter 1)
        || Name.rfind("WID_Sniper_NoScope_Athena_", 0) == 0 // Hunting Rifle (Chapter 1)
        || Name.rfind("WID_Sniper_Standard_Scope_Athena_", 0) == 0 // old Semi-Auto Sniper
        || Name.rfind("WID_Pistol_HandCannon_Athena_", 0) == 0 // Hand Cannon (Chapter 1)
        || Name.rfind("WID_DualPistol_", 0) == 0            // Dual Pistols (Chapter 1)
        || Name.rfind("WID_Hook_Gun_", 0) == 0              // Grappler (Chapter 1)
        || Name.rfind("WID_RC_Rocket_", 0) == 0             // Guided Missile (Chapter 1)
        || Name.find("Jump_Pad") != std::string_view::npos
        || Name.find("Launch_Pad") != std::string_view::npos
        || Name.find("Spike") != std::string_view::npos
        || Name.find("Campfire") != std::string_view::npos
        || Name.find("ContextTrap") != std::string_view::npos
        || Name.rfind("Athena_PurpleStuff", 0) == 0         // Slurp Juice (not in the C2S4 pool)
        || Name.rfind("Athena_Rift_Item", 0) == 0           // Rift-To-Go (Chapter 1)
        || Name.rfind("Athena_KnockGrenade", 0) == 0        // Impulse Grenade (Chapter 1)
        || Name.rfind("Athena_GasGrenade", 0) == 0;         // Stink Bomb (Chapter 1)
}

// Standard loot tier groups whose item rows must belong to the 14.40 pool. Special POI/event
// tier groups (Stark chests, boss drops, seasonal spawners) use Syndicate1440SpecialGroupAllowed.
inline bool Syndicate1440StandardLootGroup(std::string_view Group)
{
    return Group == "Loot_AthenaTreasure" || Group == "Loot_AthenaTreasure_Red" || Group == "Loot_AthenaTreasure_Blue"
        || Group == "Loot_AthenaTreasure_White" || Group == "Loot_AthenaTreasure_Yellow"
        || Group == "Loot_AthenaFloorLoot" || Group == "Loot_AthenaFloorLoot_Warmup"
        || Group == "Loot_AthenaSupplyDrop" || Group == "Loot_AthenaLlama";
}

// Intentionally special tier groups are not warned about as "unclassified" during live runs.
inline bool Syndicate1440KnownSpecialLootGroup(std::string_view Group)
{
    for (auto Token : { "Stark", "Doom", "HighTower", "Hightower", "Boss", "Event",
                        "Fortnitemares", "Halloween", "Witch", "Midas", "Haunted", "Spooky" })
        if (Group.find(Token) != std::string_view::npos) return true;
    return false;
}

// Single row-filter decision shared by the live loot path and the unit tests.
inline bool Syndicate1440LootRowAllowed(std::string_view Name, bool Standard)
{
    return Standard ? Syndicate1440LootAllowed(Name) : Syndicate1440SpecialGroupAllowed(Name);
}
