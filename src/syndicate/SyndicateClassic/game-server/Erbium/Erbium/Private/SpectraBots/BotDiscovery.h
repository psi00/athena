#pragma once
#include <cctype>
#include <string>

// Map discovery rules, free of engine types so Validation/ can test them.
namespace SyndicateDiscoveryRules {

inline bool HasPrefix(const std::string& Text, const char* Prefix) {
    size_t I = 0;
    for (; Prefix[I]; ++I)
        if (I >= Text.size() || std::tolower(static_cast<unsigned char>(Text[I])) != std::tolower(static_cast<unsigned char>(Prefix[I]))) return false;
    return Text.size() > I;
}

inline bool IsLandmarkTag(const std::string& Tag) { return HasPrefix(Tag, "Athena.Location.UnNamedPOI."); }

// The client keys a map location on these tags only. A volume can also carry longer tags (quest
// areas, for example) that name nothing on the map.
inline bool IsPlaceTag(const std::string& Tag) { return HasPrefix(Tag, "Athena.Location.POI.") || IsLandmarkTag(Tag); }

// Other seasons keep the revealed map until exploration has been checked on them.
inline bool ExploresByDefault(double Version) { return Version >= 14.0 && Version < 15.0; }

}
