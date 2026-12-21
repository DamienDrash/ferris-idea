// Text operations in Unicode scalars (SPEC-0383 behaviour 16), the same as the backend's: steps
// are a retain (positive number), an insert (string) or a delete (negative number). In a
// transform `a` was sequenced first, so on equal offsets its insert comes first.
const size = (s) => Array.from(s).length;
const lenOf = (step) => (typeof step === "string" ? size(step) : Math.abs(step));

function push(steps, step) {
  if (step === 0 || step === "") return;
  const n = steps.length;
  const last = steps[n - 1];
  if (typeof step === "string") {
    if (typeof last === "string") steps[n - 1] = last + step;
    // Inserts go before an adjacent delete, so equal edits have one form.
    else if (typeof last === "number" && last < 0) {
      if (typeof steps[n - 2] === "string") steps[n - 2] += step;
      else steps.splice(n - 1, 0, step);
    } else steps.push(step);
  } else if (typeof last === "number" && Math.sign(last) === Math.sign(step)) steps[n - 1] = last + step;
  else steps.push(step);
}

function take(step, n) {
  if (typeof step === "string") {
    const chars = Array.from(step);
    return [chars.slice(0, n).join(""), chars.length > n ? chars.slice(n).join("") : null];
  }
  const sign = Math.sign(step);
  return [sign * n, Math.abs(step) > n ? step - sign * n : null];
}

const ot = {
  fromOps(baseLen, ops) {
    const steps = [];
    let pos = 0;
    for (const op of ops) {
      push(steps, op.at - pos);
      push(steps, op.insert || "");
      push(steps, -(op.delete || 0));
      pos = op.at + (op.delete || 0);
    }
    push(steps, baseLen - pos);
    return steps;
  },

  toOps(steps) {
    const out = [];
    let cur = null;
    let pos = 0;
    for (const step of steps) {
      if (typeof step === "number" && step > 0) {
        if (cur) out.push(cur);
        cur = null;
        pos += step;
      } else {
        cur = cur || { at: pos, delete: 0, insert: "" };
        if (typeof step === "string") cur.insert += step;
        else { cur.delete -= step; pos -= step; }
      }
    }
    if (cur) out.push(cur);
    return out;
  },

  apply(text, steps) {
    const chars = Array.from(text);
    const out = [];
    let at = 0;
    for (const step of steps) {
      if (typeof step === "string") out.push(step);
      else if (step > 0) { out.push(chars.slice(at, at + step).join("")); at += step; }
      else at -= step;
    }
    return out.join("");
  },

  // The smallest edit that turns `before` into `after`: one range.
  diff(before, after) {
    const a = Array.from(before);
    const b = Array.from(after);
    let head = 0;
    while (head < a.length && head < b.length && a[head] === b[head]) head++;
    let tail = 0;
    while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
    const steps = [];
    push(steps, head);
    push(steps, b.slice(head, b.length - tail).join(""));
    push(steps, -(a.length - head - tail));
    push(steps, tail);
    return steps;
  },

  transform(a, b) {
    const a2 = [];
    const b2 = [];
    let ia = 0;
    let ib = 0;
    let x = a[ia++];
    let y = b[ib++];
    while (x !== undefined || y !== undefined) {
      if (typeof x === "string") {
        push(b2, size(x));
        push(a2, x);
        x = a[ia++];
      } else if (typeof y === "string") {
        push(a2, size(y));
        push(b2, y);
        y = b[ib++];
      } else {
        if (x === undefined || y === undefined) throw new Error("edits of texts of different lengths");
        const m = Math.min(lenOf(x), lenOf(y));
        const [p, prest] = take(x, m);
        const [q, qrest] = take(y, m);
        if (p > 0 && q > 0) { push(a2, m); push(b2, m); }
        else if (p < 0 && q > 0) push(a2, -m);
        else if (p > 0 && q < 0) push(b2, -m);
        x = prest !== null ? prest : a[ia++];
        y = qrest !== null ? qrest : b[ib++];
      }
    }
    return [a2, b2];
  },

  compose(a, b) {
    const out = [];
    let ia = 0;
    let ib = 0;
    let x = a[ia++];
    let y = b[ib++];
    while (x !== undefined || y !== undefined) {
      if (typeof x === "number" && x < 0) { push(out, x); x = a[ia++]; }
      else if (typeof y === "string") { push(out, y); y = b[ib++]; }
      else {
        if (x === undefined || y === undefined) throw new Error("the second edit does not follow the first");
        const m = Math.min(lenOf(x), lenOf(y));
        const [p, prest] = take(x, m);
        const [q, qrest] = take(y, m);
        if (typeof p === "string") { if (q > 0) push(out, p); }
        else if (q > 0) push(out, m);
        else push(out, -m);
        x = prest !== null ? prest : a[ia++];
        y = qrest !== null ? qrest : b[ib++];
      }
    }
    return out;
  },

  // Where offset `at` (in scalars) goes through `steps`; an insert at `at` pushes it on.
  move(at, steps) {
    let pos = 0;
    let out = at;
    for (const step of steps) {
      if (pos > at) break;
      if (typeof step === "string") out += size(step);
      else if (step > 0) pos += step;
      else { out -= Math.min(-step, at - pos); pos -= step; }
    }
    return out;
  },
};
