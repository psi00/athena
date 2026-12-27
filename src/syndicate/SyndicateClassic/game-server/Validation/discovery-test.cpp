#include "../Erbium/Erbium/Private/SpectraBots/BotDiscovery.h"
#include <cstdio>

using namespace SyndicateDiscoveryRules;

static int Failures = 0;
static void Check(bool Ok, const char* Name) { if (!Ok) { ++Failures; std::printf("FAIL %s\n", Name); } }

int main() {
    Check(IsPlaceTag("Athena.Location.POI.SlurpySwamp"), "named location");
    Check(IsPlaceTag("athena.location.poi.slurpyswamp"), "tag case is ignored");
    Check(IsPlaceTag("Athena.Location.UnNamedPOI.Landmark.Example"), "landmark");
    Check(IsLandmarkTag("Athena.Location.UnnamedPOI.Example"), "landmark, other casing");
    Check(!IsLandmarkTag("Athena.Location.POI.SlurpySwamp"), "named location is not a landmark");
    Check(!IsPlaceTag("Athena.Quests.Location.TomatoHouse.Lettuce.Cellar"), "quest area");
    Check(!IsPlaceTag("Athena.Location.POI"), "parent tag");
    Check(!IsPlaceTag("Athena.Location.POI."), "empty place name");
    Check(!IsPlaceTag(""), "empty tag");
    Check(ExploresByDefault(14.40) && ExploresByDefault(14.0), "season 14 explores");
    Check(!ExploresByDefault(12.50) && !ExploresByDefault(15.0), "other seasons stay revealed");
    if (!Failures) std::printf("discovery-test: ok\n");
    return Failures ? 1 : 0;
}
