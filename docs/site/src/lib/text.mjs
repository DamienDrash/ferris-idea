// Small text helpers for generated pages.
export const escape = (s) =>
  String(s).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');

// Plain text with `code` spans, as the program's descriptions write them, to safe HTML.
export const inlineCode = (s) =>
  escape(s).replace(/`([^`]+)`/g, (_, c) => `<code>${c}</code>`);

// The note MCP adds to tools whose results carry untrusted text ("Untrusted (files): …").
const UNTRUSTED = /\s*Untrusted \(([^)]*)\):[^.]*\.\s*$/;
export function splitDescription(d) {
  const m = UNTRUSTED.exec(d);
  return { text: m ? d.slice(0, m.index) : d, untrusted: m ? m[1] : null };
}

// The first sentence, for lists.
export function firstSentence(s) {
  const m = /^(.+?[.!?])(\s|$)/s.exec(s);
  return (m ? m[1] : s).trim();
}

export const DOMAINS = {
  code: 'Code insight and refactoring',
  workspace: 'Workspace and files',
  database: 'Databases',
  execution: 'Run, test and tasks',
  debug: 'Debugger',
  git: 'Version control',
  remote: 'Remote, rooms and agents',
  containers: 'Containers and Kubernetes',
  web: 'HTTP and web',
  ui: 'Window and UI driver',
  other: 'Other',
};
