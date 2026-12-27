// Draws up to `count` random daily quests the player does not have yet. Fewer can be left, so the result can be shorter.
export function pickDailyQuests(quests, items, count = 3) {
  const owned = new Set(Object.values(items || {}).map((item) => String(item?.templateId || "").toLowerCase()));
  const candidates = quests.filter((quest) => !owned.has(quest.templateId.toLowerCase()));
  const picked = [];
  while (picked.length < count && candidates.length > 0) {
    picked.push(candidates.splice(Math.floor(Math.random() * candidates.length), 1)[0]);
  }
  return picked;
}
