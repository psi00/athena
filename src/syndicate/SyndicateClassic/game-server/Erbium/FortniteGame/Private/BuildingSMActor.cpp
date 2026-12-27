#include "pch.h"
#include <string>
void SyndicateRecordStatText(AActor* PlayerController, long long StatEvent, int32 Count, const std::string& TargetJson, const std::string& SourceJson, const std::string& ContextJson);
#include "../Public/BuildingSMActor.h"
#include "../../Engine/Public/DataTableFunctionLibrary.h"
#include "../Public/FortGameStateAthena.h"
#include "../Public/FortGameMode.h"
#include "../Public/FortWeapon.h"
#include "../Public/FortKismetLibrary.h"
#include "../Public/FortPlayerControllerAthena.h"
#include "../Public/SyndicateTrapOwners.h"
#include "../../Erbium/Public/Configuration.h"


static bool SyndicateSetBuildingHealth(ABuildingSMActor* Wall, float Value)
{
	if (!Wall || Wall->bActorIsBeingDestroyed) return false;
	auto O = Wall->GetOffset("BuildingAttributeSet");
	auto Set = O == uint32(-1) ? nullptr : GetFromOffset<UObject*>(Wall, O);
	auto Type = FindStruct("FortGameplayAttributeData");
	if (!Set || !Type || !std::isfinite(Value)) return false;
	auto Prop = Set->GetProperty("Health");
	auto Off = Set->GetOffset("Health");
	if (!Prop || Off == uint32(-1)) return false;
	auto Size = GetFromOffset<uint32>(Prop, Offsets::ElementSize);
	for (auto Name : { "BaseValue", "CurrentValue", "UnclampedBaseValue", "UnclampedCurrentValue" })
	{
		auto F = Type->GetOffset(Name);
		if (F != uint32(-1) && F + 4 <= Size) memcpy((uint8*)Set + Off + F, &Value, 4);
	}
	if (auto Rep = Set->GetFunction("OnRep_Health"))
	{
		auto RSize = Rep->GetParamsNamed().Size;
		if (RSize == 0) Set->ProcessEvent(Rep, nullptr);
		else { std::vector<uint8> Params(RSize, 0); Set->ProcessEvent(Rep, Params.data()); }
	}
	Wall->ForceNetUpdate();
	return true;
}

// Map pieces and finished builds are net dormant: a health change or destruction on the server is not
// sent to players until the piece is woken up.
static void SyndicateWakeBuilding(ABuildingSMActor* Wall)
{
	if (auto Flush = Wall->GetFunction("FlushNetDormancy")) Wall->ProcessEvent(Flush, nullptr);
	Wall->SetNetDormancy(1); // DORM_Awake
}

static void SyndicatePlayBuildingAnim(ABuildingSMActor* Wall, const char* Name)
{
	auto Anims = FindEnum("EBuildingAnim");
	auto Anim = Anims ? Anims->GetValue(Name) : -1;
	auto Request = Wall->GetFunction("MulticastRequestBuildingAnimation");
	if (Anim >= 0 && Anim < 256 && Request && Request->GetParamsNamed().Size == 1)
		Wall->Call<void>(Request, uint8(Anim));
}

static void SyndicateFireBuildingEvent(ABuildingSMActor* Wall, const char* EventName, float Damage, AActor* DamageCauser, AActor* InstigatedBy, __int64 HitInfo, __int64 EffectContext)
{
	auto Event = Wall ? Wall->GetFunction(EventName) : nullptr;
	if (!Event) return;
	auto Params = Event->GetParamsNamed();
	std::vector<uint8> Data(Params.Size, 0);
	for (auto& P : Params.NameOffsetMap)
	{
		if (P.Offset + P.ElementSize > Data.size()) continue;
		auto D = Data.data() + P.Offset;
		if (P.Name == "Damage") memcpy(D, &Damage, (std::min)(P.ElementSize, (uint32)4));
		else if (P.Name == "DamageCauser") memcpy(D, &DamageCauser, (std::min)(P.ElementSize, (uint32)sizeof(void*)));
		else if (P.Name == "InstigatedBy") memcpy(D, &InstigatedBy, (std::min)(P.ElementSize, (uint32)sizeof(void*)));
		else if (P.Name == "HitInfo" && HitInfo) memcpy(D, (const void*)HitInfo, (std::min)(P.ElementSize, (uint32)0x100));
		else if (P.Name == "EffectContext" && EffectContext) memcpy(D, (const void*)EffectContext, (std::min)(P.ElementSize, (uint32)16));
	}
	Wall->ProcessEvent(Event, Data.data());
}

void ABuildingSMActor::OnDamageServer(ABuildingSMActor* Actor, float Damage, FGameplayTagContainer DamageTags, FVector Momentum, __int64 HitInfo, AActor* InstigatedBy, AActor* DamageCauser, __int64 EffectContext)
{
	if (VersionInfo.FortniteVersion >= 13.f)
	{
		static int Logged = 0;
		if (Logged++ < 200)
		{
			char L[320];
			snprintf(L, sizeof(L), "[Syndicate] OnDamageServer actor=%s cls=%s dmg=%.1f h0=%.0f placed=%d canDmg=%d inst=%s causer=%s\n",
				Actor ? Actor->Name.ToString().c_str() : "null",
				Actor && Actor->Class ? Actor->Class->Name.ToString().c_str() : "?",
				Damage,
				Actor ? Actor->GetHealth() : -1.f,
				Actor && Actor->HasbPlayerPlaced() ? int(Actor->bPlayerPlaced) : -1,
				Actor && Actor->HasbCanBeDamaged() ? int(Actor->bCanBeDamaged) : -1,
				InstigatedBy ? InstigatedBy->Class->Name.ToString().c_str() : "null",
				DamageCauser ? DamageCauser->Class->Name.ToString().c_str() : "null");
			printf("%s", L); fflush(stdout);
		}
	}
	const float HealthBeforeOG = (Actor && !Actor->bActorIsBeingDestroyed) ? Actor->GetHealth() : -1.f;
	auto FinishDestroy = [&]() {
		if (!Actor || Actor->bActorIsBeingDestroyed) return;
		// No invisible zero-health collision left behind for the next hit.
		if (auto Collision = Actor->GetFunction("SetActorEnableCollision")) Actor->Call<void>(Collision, false);
		if (Actor->HasbDestroyed()) Actor->bDestroyed = true;
		Actor->K2_DestroyActor();
	};
	auto ForwardOG = [&]() {
		if (VersionInfo.FortniteVersion >= 13.f && Actor && !Actor->bActorIsBeingDestroyed && Damage > 0.f)
			SyndicateWakeBuilding(Actor);
		OnDamageServerOG(Actor, Damage, DamageTags, Momentum, HitInfo, InstigatedBy, DamageCauser, EffectContext);
		if (VersionInfo.FortniteVersion >= 13.f && Actor && !Actor->bActorIsBeingDestroyed && Damage > 0.f && HealthBeforeOG > 1.f)
		{
			const float After = Actor->GetHealth();
			if (std::isfinite(After) && After >= HealthBeforeOG - .01f)
			{
				bool CanDamage = true;
				if (auto Prop = Actor->GetProperty("bCanBeDamaged"))
				{
					auto O = Actor->GetOffset("bCanBeDamaged");
					if (O != uint32(-1) && !(GetFromOffset<uint8>(Actor, O) & Prop->GetFieldMask())) CanDamage = false;
				}
				if (!CanDamage)
				{
					static int RefusedLogs = 0;
					if (RefusedLogs++ < 20) { printf("[Syndicate] OnDamageServer: %s cannot be damaged\n", Actor->Name.ToString().c_str()); fflush(stdout); }
				}
				else
				{
					const float Next = (std::max)(0.f, HealthBeforeOG - Damage);
					static int FallbackLogs = 0;
					if (FallbackLogs++ < 20) { printf("[Syndicate] OnDamageServer health fallback %.0f -> %.0f (dmg %.1f)\n", HealthBeforeOG, Next, Damage); fflush(stdout); }
					if (!SyndicateSetBuildingHealth(Actor, Next))
					{
						static int FailLogs = 0;
						if (FailLogs++ < 20) { printf("[Syndicate] OnDamageServer health fallback failed on %s\n", Actor->Name.ToString().c_str()); fflush(stdout); }
					}
					else if (Next > 0.f)
						SyndicatePlayBuildingAnim(Actor, "EBA_Breaking");
					else
					{
						SyndicatePlayBuildingAnim(Actor, "EBA_Destruction");
						if (!Actor->HasbDestroyed() || !Actor->bDestroyed)
							SyndicateFireBuildingEvent(Actor, "OnDeathServer", Damage, DamageCauser, InstigatedBy, HitInfo, EffectContext);
						FinishDestroy();
					}
				}
			}
		}
	};
	// UWorld::GetWorld() goes through Engine->GameViewport, which is transiently null while the map
	// switches (client presses Play / travel). Damage events can still fire during that teardown and
	// used to crash here reading World->GameState (access violation at 0x118).
	auto World = UWorld::GetWorld();
	if (!World)
	{
		ForwardOG();
		return;
	}
	auto GameState = ((AFortGameStateAthena*)World->GameState);
	auto GameMode = ((AFortGameMode*)World->AuthorityGameMode);
	if (!GameMode || !GameState)
	{
		ForwardOG();
		return;
	}
	auto Controller = (AFortPlayerControllerAthena*)InstigatedBy;

	/*auto bIsWeakspot = Damage == 100.f && Actor->IsA<ABuildingSMActor>() && DamageCauser->IsA<AFortWeapon>() && ((AFortWeapon*)DamageCauser)->WeaponData->IsA(UFortWeaponMeleeItemDefinition::StaticClass());

	if (bIsWeakspot)
	{
		FGameplayTagContainer TargetTags{};

		auto Interface = (IGameplayTagAssetInterface*)Actor->GetInterface(IGameplayTagAssetInterface::StaticClass());
		if (Interface)
		{
			auto GetOwnedGameplayTags = (void(*)(IGameplayTagAssetInterface*, FGameplayTagContainer*))Interface->Vft[0x2];
			GetOwnedGameplayTags(Interface, &TargetTags);
			//Interface->GetOwnedGameplayTags(&TargetTags);
		}

		// add Quest.MetaData.HitWeakSpot to source tags

		if (Controller)
			Controller->GetQuestManager(1)->SendStatEvent(Controller, EFortQuestObjectiveStatEvent::GetComplexCustom(), 1, Actor, TargetTags);
	}*/

	// Syndicate challenges: "destroy trees / rocks / cars / cacti" (Destroy stat). The engine never sent it on
	// these servers, so those challenges did not move. Any weapon counts, only world objects (not builds).
	if (InstigatedBy && InstigatedBy->IsA<AFortPlayerControllerAthena>() && Actor && Actor->IsA<ABuildingSMActor>() && !Actor->bPlayerPlaced
		&& Actor->GetHealth() > 1 && Actor->GetHealth() - Damage <= 0 && EFortQuestObjectiveStatEvent::HasDestroy())
	{
		if (auto Quests = Controller->GetQuestManager(1))
		{
			FGameplayTagContainer TargetTags{};
			auto Interface = (IGameplayTagAssetInterface*)Actor->GetInterface(IGameplayTagAssetInterface::StaticClass());
			if (Interface) { auto GetOwnedGameplayTags = (void(*)(IGameplayTagAssetInterface*, FGameplayTagContainer*))Interface->Vft[0x2]; GetOwnedGameplayTags(Interface, &TargetTags); }
			Quests->SendStatEvent(Controller, EFortQuestObjectiveStatEvent::GetDestroy(), 1, true, Actor, TargetTags);
			TargetTags.GameplayTags.Free(); TargetTags.ParentTags.Free();
		}
	}

	if (!InstigatedBy || !Actor->IsA<ABuildingSMActor>() || Actor->bPlayerPlaced || Actor->GetHealth() == 1 || (Actor->HasbAllowResourceDrop() && !Actor->bAllowResourceDrop))
	{
		ForwardOG();
		return;
	}
	if (!DamageCauser || !DamageCauser->IsA<AFortWeapon>() || !((AFortWeapon*)DamageCauser)->WeaponData->IsA(UFortWeaponMeleeItemDefinition::StaticClass()))
	{
		ForwardOG();
		return;
	}

	// No harvesting from inside a vehicle (a Baller driver could swing the pickaxe through the ball and collect
	// materials). The hit does nothing.
	if (InstigatedBy->IsA<AFortPlayerControllerAthena>())
		if (auto Pawn = ((AFortPlayerControllerAthena*)InstigatedBy)->MyFortPawn)
		{
			static auto GetVehicleFunc = Pawn->GetFunction("GetVehicleActor") ? Pawn->GetFunction("GetVehicleActor") : Pawn->GetFunction("GetVehicle");
			if (GetVehicleFunc && Pawn->Call<AActor*>(GetVehicleFunc))
				return;
		}

	auto Resource = UFortKismetLibrary::K2_GetResourceItemDefinition(Actor->ResourceType);
	if (!Resource)
	{
		ForwardOG();
		return;
	}
	auto MaxMat = Resource->GetMaxStackSize();

	
    static auto Playlist = VersionInfo.FortniteVersion >= 3.5 && GameMode->HasWarmupRequiredPlayerCount() ? (GameMode->GameState->HasCurrentPlaylistInfo() ? GameMode->GameState->CurrentPlaylistInfo.BasePlaylist : GameMode->GameState->CurrentPlaylistData) : nullptr;
	static auto GameData = Playlist ? Playlist->ResourceRates.Get() : nullptr;
	if (!GameData)
		GameData = FindObject<UCurveTable>(GameMode->HasWarmupRequiredPlayerCount() ? L"/Game/Athena/Balance/DataTables/AthenaResourceRates.AthenaResourceRates" : L"/Game/Balance/DataTables/ResourceRates.ResourceRates");

	int ResCount = 0;
	if (Actor->HasBuildingResourceAmountOverride())
	{
		FCurveTableRowHandle& BuildingResourceAmountOverride = Actor->BuildingResourceAmountOverride;

		if (BuildingResourceAmountOverride.RowName.ComparisonIndex > 0)
		{
			float Out = 0.f;
			UDataTableFunctionLibrary::EvaluateCurveTableRow(GameData, BuildingResourceAmountOverride.RowName, 0.f, nullptr, &Out, FString());

			float RC = Out / (Actor->GetMaxHealth() / Damage);

			ResCount = (int)round(RC);
		}
	}
	else
	{
		auto ClassData = Actor->GetClassData();
		FCurveTableRowHandle& BuildingResourceAmountOverride = ClassData->BuildingResourceAmountOverride;

		if (BuildingResourceAmountOverride.RowName.ComparisonIndex > 0)
		{
			float Out = 0.f;
			UDataTableFunctionLibrary::EvaluateCurveTableRow(GameData, BuildingResourceAmountOverride.RowName, 0.f, nullptr, &Out, FString());

			float RC = Out / (Actor->GetMaxHealth() / Damage);

			ResCount = (int)round(RC);
		}
	}

	if (ResCount > 0)
	{
		auto ItemP = Controller->WorldInventory->Inventory.ItemInstances.Search([&](UFortWorldItem* entry)
			{
				return entry->ItemEntry.ItemDefinition == Resource;
			});
		auto itemEntry = Controller->WorldInventory->Inventory.ReplicatedEntries.Search([&](FFortItemEntry& entry)
			{
				return entry.ItemDefinition == Resource;
			}, FFortItemEntry::Size());

		if (ItemP)
		{
			auto Item = *ItemP;

			/*for (int i = 0; i < Item->ItemEntry.StateValues.Num(); i++)
			{
				auto& StateValue = Item->ItemEntry.StateValues.Get(i, FFortItemEntryStateValue::Size());

				if (StateValue.StateType != 2)
					continue;

				StateValue.IntValue = 0;
			}*/


			itemEntry->Count += ResCount;
			if (itemEntry->Count > MaxMat)
			{
				AFortInventory::SpawnPickup(Controller->Pawn->K2_GetActorLocation(), Item->ItemEntry.ItemDefinition, itemEntry->Count - MaxMat, 0, EFortPickupSourceTypeFlag::GetTossed(), EFortPickupSpawnSource::GetUnset(), Controller->MyFortPawn);
				itemEntry->Count = MaxMat;
			}

			for (int i = 0; i < itemEntry->StateValues.Num(); i++)
			{
				auto& StateValue = itemEntry->StateValues.Get(i, FFortItemEntryStateValue::Size());

				if (StateValue.StateType != 2)
					continue;

				StateValue.IntValue = 0;
				break;
			}


			Item->ItemEntry.Count = itemEntry->Count;
			Controller->WorldInventory->UpdateEntry(*itemEntry);
			Item->ItemEntry.bIsDirty = true;
		}
		else
		{
			if (ResCount > MaxMat)
			{
				AFortInventory::SpawnPickup(Controller->Pawn->K2_GetActorLocation(), Resource, ResCount - MaxMat, 0, EFortPickupSourceTypeFlag::GetTossed(), EFortPickupSpawnSource::GetUnset(), Controller->MyFortPawn);
				ResCount = MaxMat;
			}

			Controller->WorldInventory->GiveItem(Resource, ResCount, 0, 0, false);
		}
	}


	// Syndicate challenges: "collect N wood / stone / metal" (Collect stat with Building.Resource.<Type>).
	// Harvesting adds materials straight to the inventory, which the engine never reported as a stat.
	if (ResCount > 0 && EFortQuestObjectiveStatEvent::HasCollect())
	{
		std::string Kind = Resource->Name.ToString().c_str();
		const char* Tag = Kind.find("Wood") != std::string::npos ? "Wood" : Kind.find("Stone") != std::string::npos ? "Stone" : Kind.find("Metal") != std::string::npos ? "Metal" : nullptr;
		if (Tag)
			SyndicateRecordStatText(Controller, EFortQuestObjectiveStatEvent::GetCollect(), ResCount,
				std::string("[\"Building.Resource.") + Tag + "\",\"Building.Resource\"]", "[\"Homebase.Class\"]", "[\"Athena.Playlist\"]");
	}

	if (ResCount > 0)
		Controller->ClientReportDamagedResourceBuilding(Actor, ResCount == 0 ? EFortResourceType(EFortResourceType__Enum::GetNone()) : Actor->ResourceType, ResCount, Actor->GetHealth() - Damage <= 0, Damage == 100.f);

	Actor->ForceNetUpdate();
	ForwardOG(); return;
}

uint32 SpawnDecoVft = 0;
uint32 ShouldAllowServerSpawnDecoVft = 0;
void AFortDecoTool::ServerSpawnDeco_(UObject* Context, FFrame& Stack)
{
	FVector Location;
	FRotator Rotation;
	ABuildingSMActor* AttachedActor;
	uint8_t InBuildingAttachmentType;
	Stack.StepCompiledIn(&Location);
	Stack.StepCompiledIn(&Rotation);
	Stack.StepCompiledIn(&AttachedActor);
	Stack.StepCompiledIn(&InBuildingAttachmentType);
	Stack.IncrementCode();
	auto DecoTool = (AFortDecoTool*)Context;

	auto Pawn = (AFortPlayerPawnAthena*)DecoTool->Owner;
	if (!Pawn)
		return;
	auto PlayerController = (AFortPlayerControllerAthena*)Pawn->Controller;
	if (!PlayerController)
		return;

	if (VersionInfo.FortniteVersion >= 18) // idk when they stripped it, guessing s18
	{
		auto ItemDefinition = (UFortDecoItemDefinition*)DecoTool->ItemDefinition;

		if (auto ContextTrap = DecoTool->Cast<AFortDecoTool_ContextTrap>() ? DecoTool->Cast<AFortDecoTool_ContextTrap>()->GetContextTrap() : nullptr) {
			switch ((int)InBuildingAttachmentType) {
			case 0:
			case 6:
				if (ContextTrap->FloorTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->FloorTrap;
				break;
			case 7:
			case 2:
				if (ContextTrap->CeilingTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->CeilingTrap;
				break;
			case 1:
				if (ContextTrap->WallTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->WallTrap;
				break;
			case 8:
				if (ContextTrap->StairTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->StairTrap;
				break;
			}
		}

		auto ShouldAllowServerSpawnDeco = (bool (*)(AFortDecoTool*, FVector&, FRotator&, ABuildingSMActor*, uint8_t)) DecoTool->Vft[ShouldAllowServerSpawnDecoVft];

		if (ShouldAllowServerSpawnDecoVft && !ShouldAllowServerSpawnDeco(DecoTool, Location, Rotation, AttachedActor, InBuildingAttachmentType))
			return;

		ABuildingSMActor* NewTrap = nullptr;
		if (VersionInfo.FortniteVersion >= 27)
		{
			auto SpawnDeco = (ABuildingSMActor * (*)(AFortDecoTool*, TSubclassOf<ABuildingSMActor>&, FVector&, FRotator&, ABuildingSMActor*, int, uint8_t)) DecoTool->Vft[SpawnDecoVft];

			TSubclassOf<ABuildingSMActor> SubclassOf;
			SubclassOf.ClassPtr = ItemDefinition->BlueprintClass.Get();
			NewTrap = SpawnDecoVft ? SpawnDeco(DecoTool, SubclassOf, Location, Rotation, AttachedActor, 0, InBuildingAttachmentType) : nullptr;
		}
		else
		{
			auto SpawnDeco = (ABuildingSMActor * (*)(AFortDecoTool*, UClass*, FVector&, FRotator&, ABuildingSMActor*, int, uint8_t)) DecoTool->Vft[SpawnDecoVft];

			NewTrap = SpawnDecoVft ? SpawnDeco(DecoTool, ItemDefinition->BlueprintClass.Get(), Location, Rotation, AttachedActor, 0, InBuildingAttachmentType) : nullptr;
		}

		auto Resource = UFortKismetLibrary::GetDefaultObj()->K2_GetResourceItemDefinition(AttachedActor->ResourceType);
		auto item = PlayerController->WorldInventory->Inventory.ItemInstances.Search([&](UFortWorldItem* Item) {
			return Item->ItemEntry.ItemDefinition == DecoTool->ItemDefinition;
			});
		auto itemEntry = PlayerController->WorldInventory->Inventory.ReplicatedEntries.Search([&](FFortItemEntry& entry) {
			return entry.ItemDefinition == DecoTool->ItemDefinition;
			}, FFortItemEntry::Size());
		if (!itemEntry)
			return;

		itemEntry->Count--;
		if (itemEntry->Count <= 0)
			PlayerController->WorldInventory->Remove(itemEntry->ItemGuid);
		else
		{
			(*item)->ItemEntry.Count = itemEntry->Count;
			PlayerController->WorldInventory->UpdateEntry(*itemEntry);
			(*item)->ItemEntry.bIsDirty = true;
		}

		/*if (NewTrap && NewTrap->TeamIndex != ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex)
		{
			NewTrap->TeamIndex = ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;
			NewTrap->Team = NewTrap->TeamIndex;
		}*/
	}

	if (VersionInfo.FortniteVersion < 18)
	{
		callOG(DecoTool, Stack.GetCurrentNativeFunction(), ServerSpawnDeco, Location, Rotation, AttachedActor, InBuildingAttachmentType);
		if (auto State = (AFortPlayerStateAthena*)PlayerController->PlayerState)
			SyndicateTrapOwners::Record(float(Location.X), float(Location.Y), float(Location.Z), State, int(State->TeamIndex));

		/*static auto TrapClass = FindClass("BuildingTrap");
		auto trapPtr = AttachedActor->AttachedBuildingActors.Search([&](ABuildingSMActor*& actor) {
			return actor->IsA(TrapClass) && actor->Team != ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;
			});

		auto trap = trapPtr ? *trapPtr : nullptr;
		*if (trap) {
			trap->Team = ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;

			if (trap->HasTeamIndex())
				trap->TeamIndex = trap->Team;
		}*/
	}
}

void AFortDecoTool_ContextTrap::ServerSpawnDeco_Implementation(UObject* Context, FFrame& Stack)
{
	auto& Location = *(FVector*)Stack.Locals;
	auto& Rotation = *(FRotator*)(__int64(Stack.Locals) + FVector::Size());
	auto& AttachedActor = *(ABuildingSMActor**)(__int64(Stack.Locals) + FVector::Size() + FRotator::Size());
	auto& InBuildingAttachmentType = *(uint8_t*)(__int64(Stack.Locals) + FVector::Size() + FRotator::Size() + 8);
	auto DecoTool = (AFortDecoTool_ContextTrap*)Context;

	auto Pawn = (AFortPlayerPawnAthena*)DecoTool->Owner;
	if (!Pawn)
		return;
	auto PlayerController = (AFortPlayerControllerAthena*)Pawn->Controller;
	if (!PlayerController)
		return;

	if (VersionInfo.FortniteVersion >= 18) // idk when they stripped it, guessing s18
	{
		auto ItemDefinition = (UFortDecoItemDefinition*)DecoTool->ItemDefinition;

		if (auto ContextTrap = DecoTool->Cast<AFortDecoTool_ContextTrap>() ? DecoTool->Cast<AFortDecoTool_ContextTrap>()->GetContextTrap() : nullptr) {
			switch ((int)InBuildingAttachmentType) {
			case 0:
			case 6:
				if (ContextTrap->FloorTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->FloorTrap;
				break;
			case 7:
			case 2:
				if (ContextTrap->CeilingTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->CeilingTrap;
				break;
			case 1:
				if (ContextTrap->WallTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->WallTrap;
				break;
			case 8:
				if (ContextTrap->StairTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->StairTrap;
				break;
			}
		}

		auto ShouldAllowServerSpawnDeco = (bool (*)(AFortDecoTool*, FVector&, FRotator&, ABuildingSMActor*, uint8_t)) DecoTool->Vft[ShouldAllowServerSpawnDecoVft];

		if (ShouldAllowServerSpawnDecoVft && !ShouldAllowServerSpawnDeco(DecoTool, Location, Rotation, AttachedActor, InBuildingAttachmentType))
			return;

		ABuildingSMActor* NewTrap = nullptr;
		if (VersionInfo.FortniteVersion >= 27)
		{
			auto SpawnDeco = (ABuildingSMActor * (*)(AFortDecoTool*, TSubclassOf<ABuildingSMActor>&, FVector&, FRotator&, ABuildingSMActor*, int, uint8_t)) DecoTool->Vft[SpawnDecoVft];

			TSubclassOf<ABuildingSMActor> SubclassOf;
			SubclassOf.ClassPtr = ItemDefinition->BlueprintClass.Get();
			NewTrap = SpawnDecoVft ? SpawnDeco(DecoTool, SubclassOf, Location, Rotation, AttachedActor, 0, InBuildingAttachmentType) : nullptr;
		}
		else
		{
			auto SpawnDeco = (ABuildingSMActor * (*)(AFortDecoTool*, UClass*, FVector&, FRotator&, ABuildingSMActor*, int, uint8_t)) DecoTool->Vft[SpawnDecoVft];

			NewTrap = SpawnDecoVft ? SpawnDeco(DecoTool, ItemDefinition->BlueprintClass.Get(), Location, Rotation, AttachedActor, 0, InBuildingAttachmentType) : nullptr;
		}

		auto Resource = UFortKismetLibrary::GetDefaultObj()->K2_GetResourceItemDefinition(AttachedActor->ResourceType);
		auto item = PlayerController->WorldInventory->Inventory.ItemInstances.Search([&](UFortWorldItem* Item) {
			return Item->ItemEntry.ItemDefinition == DecoTool->ItemDefinition;
			});
		auto itemEntry = PlayerController->WorldInventory->Inventory.ReplicatedEntries.Search([&](FFortItemEntry& entry) {
			return entry.ItemDefinition == DecoTool->ItemDefinition;
			}, FFortItemEntry::Size());
		if (!itemEntry)
			return;

		itemEntry->Count--;
		if (itemEntry->Count <= 0)
			PlayerController->WorldInventory->Remove(itemEntry->ItemGuid);
		else
		{
			(*item)->ItemEntry.Count = itemEntry->Count;
			PlayerController->WorldInventory->UpdateEntry(*itemEntry);
			(*item)->ItemEntry.bIsDirty = true;
		}

		/*if (NewTrap && NewTrap->TeamIndex != ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex)
		{
			NewTrap->TeamIndex = ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;
			NewTrap->Team = NewTrap->TeamIndex;
		}*/
	}

	if (VersionInfo.FortniteVersion < 18)
	{
		ServerSpawnDeco_ImplementationOG(Context, Stack);
		if (auto State = (AFortPlayerStateAthena*)PlayerController->PlayerState)
			SyndicateTrapOwners::Record(float(Location.X), float(Location.Y), float(Location.Z), State, int(State->TeamIndex));
		
		/*static auto TrapClass = FindClass("BuildingTrap");
		auto trapPtr = AttachedActor->AttachedBuildingActors.Search([&](ABuildingSMActor*& actor) {
			return actor->IsA(TrapClass) && actor->Team != ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;
			});

		auto trap = trapPtr ? *trapPtr : nullptr;
		if (trap) {
			trap->Team = ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;

			if (trap->HasTeamIndex())
				trap->TeamIndex = trap->Team;
		}*/
	}
}


uint8 GetBuildingTypeFromBuildingAttachmentType(uint8 BuildingAttachmentType)
{
	if (uint8(BuildingAttachmentType) <= 7)
	{
		LONG Val = 0xC5;
		if (BitTest(&Val, uint8(BuildingAttachmentType)))
			return 1;
	}
	if (BuildingAttachmentType == 1)
		return 0;
	return 12;
}

extern uint64_t PayBuildableClassPlacementCost_;
extern uint64_t CanAffordToPlaceBuildableClass_;
extern uint64_t CantBuild_;
void AFortDecoTool::ServerCreateBuildingAndSpawnDeco(UObject* Context, FFrame& Stack)
{
	FVector BuildingLocation;
	FRotator BuildingRotation;
	FVector Location;
	FRotator Rotation;
	uint8_t InBuildingAttachmentType;
	bool bSpawnDecoOnExtraPiece;
	FVector BuildingExtraPieceLocation;
	Stack.StepCompiledIn(&BuildingLocation);
	Stack.StepCompiledIn(&BuildingRotation);
	Stack.StepCompiledIn(&Location);
	Stack.StepCompiledIn(&Rotation);
	Stack.StepCompiledIn(&InBuildingAttachmentType);
	Stack.StepCompiledIn(&bSpawnDecoOnExtraPiece);
	Stack.StepCompiledIn(&BuildingExtraPieceLocation);
	Stack.IncrementCode();
	auto Tool = (AFortDecoTool*)Context;

	auto Pawn = (AFortPlayerPawnAthena*)Tool->Owner;
	if (!Pawn)
		return;

	auto PlayerController = (AFortPlayerControllerAthena*)Pawn->Controller;
	if (!PlayerController)
		return;

	auto ItemDefinition = (UFortDecoItemDefinition*)Tool->ItemDefinition;


	if (auto ContextTrap = Tool->Cast<AFortDecoTool_ContextTrap>() ? Tool->Cast<AFortDecoTool_ContextTrap>()->GetContextTrap() : nullptr) {
		switch ((int)InBuildingAttachmentType) {
		case 0:
		case 6:
			if (ContextTrap->FloorTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->FloorTrap;
			break;
		case 7:
		case 2:
			if (ContextTrap->CeilingTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->CeilingTrap;
			break;
		case 1:
			if (ContextTrap->WallTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->WallTrap;
			break;
		case 8:
			if (ContextTrap->StairTrap) ItemDefinition = (UFortDecoItemDefinition*)ContextTrap->StairTrap;
			break;
		}
	}

	TArray<const UObject*> AutoCreateAttachmentBuildingShapes;
	for (auto& AutoCreateAttachmentBuildingShape : ItemDefinition->AutoCreateAttachmentBuildingShapes)
	{
		AutoCreateAttachmentBuildingShapes.Add(AutoCreateAttachmentBuildingShape);
	}

	auto GameState = (AFortGameStateAthena*)UWorld::GetWorld()->GameState;
	auto bIgnoreCanAffordCheck = UFortKismetLibrary::DoesItemDefinitionHaveGameplayTag(ItemDefinition, FGameplayTag(FName(L"Trap.ExtraPiece.Cost.Ignore")));
	TSubclassOf<AActor> BuildingClass{};
	auto ResourceType = PlayerController->CurrentResourceType;

	if (ItemDefinition->HasAutoCreateAttachmentBuildingResourceType() && ItemDefinition->AutoCreateAttachmentBuildingResourceType != EFortResourceType(EFortResourceType__Enum::GetNone()))
		ResourceType = ItemDefinition->AutoCreateAttachmentBuildingResourceType;
	auto BuildingType = GetBuildingTypeFromBuildingAttachmentType(InBuildingAttachmentType);

	for (auto Shape : AutoCreateAttachmentBuildingShapes)
	{
		for (auto& Class : GameState->AllPlayerBuildableClasses)
		{
			auto Default = (ABuildingSMActor*)Class->GetDefaultObj();

			UObject* EditModePatternData = nullptr;

			if (Default->HasEditModePatternData())
				EditModePatternData = Default->EditModePatternData;
			else
			{
				auto ClassData = Default->GetClassData();

				EditModePatternData = ClassData->EditModePatternData;
			}

			if (Default->ResourceType == ResourceType && Default->BuildingType == BuildingType && EditModePatternData == Shape)
			{
				BuildingClass = Class;
				goto _out;
			}
		}
	}
_out:

	FBuildingClassData BuildingClassData;
	BuildingClassData.BuildingClass = BuildingClass;
	BuildingClassData.PreviousBuildingLevel = -1;

	static auto UpgradeLevelOffset = FBuildingClassData::StaticStruct()->GetOffset("UpgradeLevel");
	if (VersionInfo.EngineVersion >= 5.3)
		*(uint8*)(__int64(&BuildingClassData) + UpgradeLevelOffset) = 0;
	else
		*(uint32*)(__int64(&BuildingClassData) + UpgradeLevelOffset) = 0;

	UFortWorldItem* Item = nullptr;
	if (!FConfiguration::bInfiniteMats)
	{
		auto CanAffordToPlaceBuildableClass = (bool(*)(AFortPlayerControllerAthena*, FBuildingClassData)) CanAffordToPlaceBuildableClass_;

		if (CanAffordToPlaceBuildableClass)
		{
			if (!CanAffordToPlaceBuildableClass(PlayerController, BuildingClassData))
				return;
		}
		else if (!PlayerController->bBuildFree)
		{
			auto Resource = UFortKismetLibrary::K2_GetResourceItemDefinition(((ABuildingSMActor*)BuildingClass->GetDefaultObj())->ResourceType);

			auto ItemP = PlayerController->WorldInventory->Inventory.ItemInstances.Search([&](UFortWorldItem* entry)
				{ return entry->ItemEntry.ItemDefinition == Resource; });

			if (!ItemP)
				return;

			Item = *ItemP;

			if (Item->ItemEntry.Count < 10)
				return;
		}
	}

	struct _Pad_0xC
	{
		uint8_t Padding[0xC];
	};
	struct _Pad_0x18
	{
		uint8_t Padding[0x18];
	};

	TArray<ABuildingSMActor*> RemoveBuildings;
	if (VersionInfo.FortniteVersion >= 27)
	{
		char _Unk_OutVar1;
		auto CantBuild = (__int64 (*)(UWorld*, TSubclassOf<AActor>&, _Pad_0x18, _Pad_0x18, bool, TArray<ABuildingSMActor*> *, char*))CantBuild_;

		if (CantBuild(UWorld::GetWorld(), BuildingClass, *(_Pad_0x18*)&BuildingLocation, *(_Pad_0x18*)&BuildingRotation, false, &RemoveBuildings, &_Unk_OutVar1))
			return;
	}
	else
	{
		char _Unk_OutVar1;
		auto CantBuild = (__int64 (*)(UWorld*, const UClass*, _Pad_0xC, _Pad_0xC, bool, TArray<ABuildingSMActor*> *, char*))CantBuild_;
		auto CantBuildNew = (__int64 (*)(UWorld*, const UClass*, _Pad_0x18, _Pad_0x18, bool, TArray<ABuildingSMActor*> *, char*))CantBuild_;

		if (VersionInfo.FortniteVersion >= 20.00 ? CantBuildNew(UWorld::GetWorld(), BuildingClass, *(_Pad_0x18*)&BuildingLocation, *(_Pad_0x18*)&BuildingRotation, false, &RemoveBuildings, &_Unk_OutVar1) : CantBuild(UWorld::GetWorld(), BuildingClass, *(_Pad_0xC*)&BuildingLocation, *(_Pad_0xC*)&BuildingRotation, false, &RemoveBuildings, &_Unk_OutVar1))
			return;
	}

	for (auto& RemoveBuilding : RemoveBuildings)
		RemoveBuilding->K2_DestroyActor();
	//RemoveBuildings.Free();

	static auto K2_SpawnBuildingActor = ABuildingSMActor::GetDefaultObj()->GetFunction("K2_SpawnBuildingActor");

	ABuildingSMActor* Building = nullptr;
	if (K2_SpawnBuildingActor)
	{
		FTransform SpawnTransform(BuildingLocation, BuildingRotation);
		Building = ABuildingSMActor::K2_SpawnBuildingActor(PlayerController, BuildingClass, SpawnTransform, PlayerController, nullptr, false, false);
	}
	else
		Building = UWorld::SpawnActor<ABuildingSMActor>(BuildingClass, BuildingLocation, BuildingRotation, PlayerController);

	Building->bPlayerPlaced = true;

	Building->InitializeKismetSpawnedBuildingActor(Building, PlayerController, true, nullptr, false);
	//UWorld::FinishSpawnActor(Building, BuildLoc, BuildRot);

	if (!PlayerController->bBuildFree && !FConfiguration::bInfiniteMats)
	{
		auto PayBuildableClassPlacementCost = (int(*)(AFortPlayerControllerAthena*, FBuildingClassData)) PayBuildableClassPlacementCost_;

		PayBuildableClassPlacementCost(PlayerController, BuildingClassData);
	}

	/*Building->Team = ((AFortPlayerStateAthena*)PlayerController->PlayerState)->TeamIndex;
	if (Building->HasTeamIndex())
		Building->TeamIndex = Building->Team;*/
	Tool->ServerSpawnDeco(Location, Rotation, Building, InBuildingAttachmentType);
}

void ABuildingSMActor::PostLoadHook()
{
	if (!GetDefaultObj()->HasBuildingResourceAmountOverride())
	{
		GetSparseClassData_ = Memcury::Scanner::FindPattern("48 83 EC ? 48 8B 81 ? ? ? ? 45 33 C0 4C 8B C9").Get();

		if (!GetSparseClassData_)
			GetSparseClassData_ = Memcury::Scanner::FindPattern("48 83 EC ? 48 8B 81 ? ? ? ? 48 85 C0 74 ? 48 83 C4 ? C3").Get();

		if (!GetSparseClassData_)
			GetSparseClassData_ = Memcury::Scanner::FindPattern("48 83 EC ? 48 8B 81 ? ? ? ? 45 33 C0 48 85 C0 75").Get();
	}
	if (VersionInfo.FortniteVersion >= 18)
	{
		SpawnDecoVft = FindSpawnDecoVft();
		ShouldAllowServerSpawnDecoVft = FindShouldAllowServerSpawnDecoVft();
	}

	auto OnDamageServerAddr = FindFunctionCall(L"OnDamageServer", VersionInfo.EngineVersion == 4.16 ? std::vector<uint8_t>{ 0x4C, 0x89, 0x4C } : VersionInfo.EngineVersion == 4.19 || VersionInfo.EngineVersion >= 4.27 ? std::vector<uint8_t>{ 0x48, 0x8B, 0xC4 } : std::vector<uint8_t>{ 0x40, 0x55 });
	if (VersionInfo.FortniteVersion >= 13.f) { printf("[Syndicate] OnDamageServer hook at %p\n", (void*)OnDamageServerAddr); fflush(stdout); }

	Utils::Hook(OnDamageServerAddr, OnDamageServer, OnDamageServerOG);

	if (VersionInfo.FortniteVersion >= 18)
		Utils::ExecHook(AFortDecoTool::GetDefaultObj()->GetFunction("ServerSpawnDeco"), AFortDecoTool::ServerSpawnDeco_, AFortDecoTool::ServerSpawnDeco_OG);
	Utils::ExecHook(AFortDecoTool::GetDefaultObj()->GetFunction("ServerCreateBuildingAndSpawnDeco"), AFortDecoTool::ServerCreateBuildingAndSpawnDeco, AFortDecoTool::ServerCreateBuildingAndSpawnDecoOG);
	if (AFortDecoTool_ContextTrap::StaticClass())
	{
		auto Func = AFortDecoTool_ContextTrap::GetDefaultObj()->GetFunction("ServerSpawnDeco");

		if (!Func)
			Func = AFortDecoTool_ContextTrap::GetDefaultObj()->GetFunction("ServerSpawnDeco_Implementation");

		if (VersionInfo.FortniteVersion >= 18)
			Utils::ExecHook(Func, AFortDecoTool_ContextTrap::ServerSpawnDeco_Implementation, AFortDecoTool_ContextTrap::ServerSpawnDeco_ImplementationOG);

		auto Func2 = AFortDecoTool_ContextTrap::GetDefaultObj()->GetFunction("ServerCreateBuildingAndSpawnDeco_Implementation");

		if (!Func2)
			Func2 = AFortDecoTool_ContextTrap::GetDefaultObj()->GetFunction("ServerCreateBuildingAndSpawnDeco");

		Utils::ExecHook(Func2, AFortDecoTool::ServerCreateBuildingAndSpawnDeco, AFortDecoTool::ServerCreateBuildingAndSpawnDecoOG);
	}
}
