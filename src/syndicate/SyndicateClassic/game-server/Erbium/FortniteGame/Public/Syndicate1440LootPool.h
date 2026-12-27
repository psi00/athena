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

inline bool Syndicate1440LootPoolItem(std::string_view Name)
{
    static constexpr std::string_view Prefixes[] = {
        // Assault weapons
        "WID_Assault_Auto_Athena_",              // Assault Rifle
        "WID_Assault_AutoHigh_Athena_",          // Assault Rifle (high tier)
        "WID_Assault_SemiAuto_Athena_",          // Burst Assault Rifle
        "WID_Assault_LMGSAW_Athena_",            // Light Machine Gun (unvaulted v14.00, Doom's Domain)
        // Shotguns
        "WID_Shotgun_Standard_Athena_",          // Pump Shotgun
        "WID_Shotgun_Combat_Athena_",            // Combat Shotgun
        // SMGs and pistols
        "WID_Pistol_Scavenger_Athena_",          // Tactical Submachine Gun
        "WID_Pistol_AutoHeavySuppressed_Athena_",// Suppressed Submachine Gun
        "WID_Pistol_SemiAuto_Athena_",           // Pistol (Common - Rare)
        "WID_Pistol_SixShooter_Athena_",         // Revolver
        // Snipers
        "WID_Sniper_BoltAction_Scope_Athena_",   // Bolt-Action Sniper Rifle
        // Utility and healing items
        "WID_Athena_FloppingRabbit",             // Fishing Rod and Pro Fishing Rod
        "WID_Athena_AppleSun",                   // Crash Pad
        "WID_Athena_HappyGhost",                 // Harpoon Gun
        "AGID_Lotus_Mustache",                   // Bandage Bazooka
        "Athena_Grenade",
        "Athena_Bandage",
        "Athena_Medkit",
        "Athena_Shields",
        "Athena_ShieldSmall",
        "Athena_DanceGrenade",                   // Boogie Bomb
        "Athena_ShockGrenade",                   // Shockwave Grenade
        "Athena_TowerGrenade",                   // Port-A-Fort
        "Athena_ChillBronco",                    // Chug Splash
        // Traps
        "TID_Context_BouncePad_Athena",          // Bouncer
        "TID_Context_FrostedTips_Athena",        // Fire Trap
        "TID_Floor_FrostedTips_Athena",          // Fire Trap (floor weapon def)
    };
    // Event/boss-only items (WID_HighTower_* mythics, AGID_Athena_Keycard_*, Fortnitemares
    // WID_Special_FiendHunter_*, WID_Figment_Launcher_Pumpkin_*) are deliberately not in this
    // standard-pool list: special POI/event groups allow them via Syndicate1440EventItem().
    for (auto Prefix : Prefixes)
        if (Name.rfind(Prefix, 0) == 0)
            return true;
    return false;
}

// Loot tables also hold ammo, resources and other non-item entries. Only the item families above
// are restricted; world items such as AthenaAmmoData*, WoodItemData, etc. stay untouched.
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
        || Name.rfind("Athena_PurpleStuff", 0) == 0         // Chug Jug (not in the C2S4 pool)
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
