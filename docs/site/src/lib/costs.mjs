// The cost model of the calculator, shared by the page script and the build check
// (scripts/gen/costs.mjs), so the numbers the page computes are the numbers that were checked.
//
// Year n of a subscription costs the n-th price of the product's list (the last one repeats), at
// the current prices or, with `from2027`, at the announced prices from the second year on (the
// first year was bought before the change, as docs/COMPARISON.md computes it).
export function yearly(product, who, year, { from2027 = false, ai = false } = {}) {
  const pick = (list, i) => list[Math.min(i, list.length - 1)];
  const later = from2027 && year > 0 ? product.from2027 ?? {} : {};
  let price;
  if (who === 'organization') price = later.organization ?? product.organization;
  else price = pick(later.individual ?? product.individual, year);
  if (ai && who === 'individual' && product.ai?.individual) price += product.ai.individual;
  return price;
}

export function total(product, { who, seats, years, from2027 = false, ai = false }) {
  let sum = 0;
  for (let y = 0; y < years; y++) sum += yearly(product, who, y, { from2027, ai });
  return sum * (who === 'organization' ? seats : 1);
}

export function money(amount, currency) {
  const symbol = currency === 'EUR' ? '€' : '$';
  return symbol + Math.round(amount).toLocaleString('en-US');
}
