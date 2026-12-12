/** Cifras de Gasto diario a partir del coste de cada día del periodo (días sin gasto incluidos). */
export function dailyStats(costs: number[], dailyBudget: number | null) {
  const n = costs.length;
  const total = costs.reduce((a, c) => a + c, 0);
  const sorted = [...costs].sort((a, b) => a - b);
  const median = n === 0 ? 0 : n % 2 ? sorted[(n - 1) / 2] : (sorted[n / 2 - 1] + sorted[n / 2]) / 2;
  const maxIndex = costs.reduce((best, c, i) => (best < 0 || c > costs[best] ? i : best), -1);
  return { total, mean: n ? total / n : 0, median, maxIndex, overBudget: dailyBudget ? costs.filter((c) => c > dailyBudget).length : null };
}
