// Runs before anything else: a script or style sheet that does not load is said on the start page instead of leaving
// it at "Loading" (SPEC-0390 behaviour 6).
"use strict";
let missing = null;
function cannotStart(why) {
  document.getElementById("start-text").textContent = "The editor could not start in this browser: " + why;
  document.getElementById("slow").hidden = true;
  // A browser may tell of a missing style sheet only after the editor has started.
  document.getElementById("ide").hidden = true;
  document.getElementById("start").hidden = false;
}
window.addEventListener("error", (event) => {
  const part = event.target.src || (event.target.rel === "stylesheet" && event.target.href);
  if (!part || missing) return;
  missing = part.split("/").pop() + " did not arrive. Load the page again.";
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", () => cannotStart(missing));
  else cannotStart(missing);
}, true);
