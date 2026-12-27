// g++ -std=c++17 -O1 -Wall -Wextra -o loot-roll-test loot-roll-test.cpp && ./loot-roll-test
#include "../Erbium/FortniteGame/Public/LootRoll.h"
#include <cstdio>
#include <set>

static int Failures = 0;
static void Check(bool Ok, const char* What)
{
    printf("%s %s\n", Ok ? "ok  " : "FAIL", What);
    if (!Ok) ++Failures;
}

int main()
{
    using namespace SyndicateLootRoll;

    std::set<int64_t> Keys;
    for (int Number = 0; Number < 20; ++Number) Keys.insert(NameKey(42, Number));
    Check(Keys.size() == 20, "numbered names with the same text stay apart");
    Check(NameKey(42, 3) != NameKey(3, 42), "text index and number are not interchangeable");
    Check(NameKey(42, 0) == 42, "a name without a number keeps its text index");

    const std::map<int, int> Weights{ { 0, 0 }, { 1, 70 }, { 2, 25 }, { 3, 5 } };
    std::map<int, int> Hits;
    for (int Roll = 0; Roll < 100; ++Roll) ++Hits[PickCategory(Weights, Roll)];
    Check(Hits[1] == 70 && Hits[2] == 25 && Hits[3] == 5, "categories follow their weights exactly");
    Check(!Hits.count(0) && !Hits.count(-1), "zero weight is never picked and every roll in range picks");
    Check(PickCategory(Weights, 100) == -1 && PickCategory(Weights, -1) == -1, "rolls out of range pick nothing");
    Check(PickCategory({}, 0) == -1, "no categories");

    Check(!ShouldFallBack(false, true, true), "an empty floor roll stays empty");
    Check(ShouldFallBack(false, true, false), "a build without floor rows still gets floor loot");
    Check(ShouldFallBack(true, false, true) && ShouldFallBack(true, false, false), "chests and ammo boxes never open empty");
    Check(!ShouldFallBack(false, false, false), "other containers are left alone");
    return Failures ? 1 : 0;
}
