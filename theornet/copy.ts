// The writing page for /projects/special: run `page theornet/copy.ts` next to
// `just site`. The website reads the text from copy.json.

interface Copy {
  text: Record<string, string>;
  /** Remarks on a slot, by its name. */
  review: Record<string, string>;
}

interface Doc {
  readonly value: Copy;
  change(edit: (draft: Copy) => void): void;
  on(listener: () => void): () => void;
}

interface Slot {
  name: string;
  label: string;
  job?: string;
  /** Fewest and most words. A guide: the layout holds at about twice that. */
  words: [number, number];
  facts?: string[];
}

interface Section {
  title: string;
  /** What the reader should think after it. */
  reader: string;
  /** The section to scroll the preview to. */
  anchor?: string;
  facts?: string[];
  slots: Slot[];
}

const PREVIEW = 'http://127.0.0.1:4321/projects/special';
/** Milliseconds without typing before saving, since each save reloads the preview. */
const PAUSE = 500;
/** The preview is laid out this wide, then scaled to fit, so it shows the desktop layout. */
const PREVIEW_WIDTH = 1280;

const STRATEGY: [string, string][] = [
  ['Who reads it', 'Someone who keeps docs or specs in a repo and has agents working from them.'],
  ['The one action', 'Copy the install prompt and paste it into an agent. GitHub comes second.'],
  ['What it does that a link checker or grep doesn’t', 'It remembers which version of a text the other side was last checked against, for one section or one region of code, in either direction.'],
  ['What it doesn’t do', 'It can’t tell whether the doc and the code agree. It says that one changed since somebody last compared them. An agent that runs `review` without looking erases the warning.'],
  ['Formatting', '**bold**, `code` and [links](https://…) work everywhere except in the search description. Bold is shown in red. Empty slots show their name in the preview, and nothing on the live page.'],
];

const pair = (name: string, words: [number, number], job?: string, facts?: string[]): Slot[] => [
  { name: `${name}.title`, label: 'Title', words: [1, 6] },
  { name: `${name}.text`, label: 'Text', job, words, facts },
];

const SECTIONS: Section[] = [
  {
    title: 'Top',
    reader: 'That happens to me.',
    slots: [
      { name: 'top.headline', label: 'Headline', job: 'Make them stop. The pitch does the explaining.', words: [2, 8] },
      {
        name: 'top.pitch',
        label: 'Pitch',
        job: 'Name the problem, then say what SPECial is. What happened that made you build it?',
        words: [20, 45],
        facts: [
          'Problem: the code changes, the doc about it doesn’t, and an agent believes the doc.',
          'Problem: an agent reads whole files to find one paragraph.',
          'A command-line tool. It links sections of Markdown to regions of code, reports when one side changes, and prints only the parts you ask for.',
        ],
      },
    ],
  },
  {
    title: 'Links',
    reader: 'I can point from anything to anything.',
    anchor: 'link',
    slots: pair('link', [15, 40], undefined, [
      'An address is `path` for a file or `path#id` for a part of it.',
      'A part is a heading that ends in `{#id}`, or lines between `@special:start id` and `@special:end` comments.',
      'Links go doc to code, code to doc, doc to doc and code to code.',
      'In code a link is a comment: `// @special: docs/auth#tokens@`. In Markdown it’s a line in the frontmatter.',
      'It doesn’t parse code, so it works in any language with one of these comment styles: `//` `#` `--` `/*` `<!--` `;` `%`.',
    ]),
  },
  {
    title: 'Staleness',
    reader: 'So that’s how I’d find out.',
    anchor: 'stale',
    slots: pair('stale', [15, 40], undefined, [
      'A link stores 12 characters of a hash of its target, as it was when somebody last compared the two.',
      '`special check` fails when the target has changed since, so CI can stop it. `--diff` shows what changed.',
      '`special review` records that you’ve compared them again. It’s the only command that writes.',
      'Reviewing one file never makes another one stale.',
      'Trailing spaces and extra blank lines don’t count as a change. Every other edit does, including a typo fix.',
      'Renaming or deleting a target is reported too, as a dangling link.',
    ]),
  },
  {
    title: 'Reading',
    reader: 'My agents would read less.',
    anchor: 'read',
    slots: pair('read', [15, 40], undefined, [
      '`special read docs/auth#tokens` prints that section and nothing else.',
      '`--depth 1` adds what it links to, `--max-tokens` limits how much is added, and `--paths` shows the sizes first.',
      '`special ls --for src/token.rs` lists the docs about a source file.',
      'Real example, SPECial’s own docs: the hashing procedure is 129 tokens. The file it’s in is 1,705, and all five docs together are 7,099.',
      'Token counts are estimates: bytes divided by four.',
    ]),
  },
  {
    title: 'Your own rules',
    reader: 'It won’t force its way of writing docs on me.',
    anchor: 'rules',
    slots: pair('rules', [15, 40], undefined, [
      'By default it checks four things: dangling links, stale links, duplicate IDs and broken syntax.',
      'A profile, a TOML file, adds your own: required fields, allowed values, filename prefixes, size budgets, kinds of link.',
      'One profile is built in, `standard`: every doc has a summary and a level from L0 (why) to L3 (implementation).',
      'Profiles are data. There is no rule language and no plugins.',
    ]),
  },
  {
    title: 'Install',
    reader: 'I can have it in a minute.',
    anchor: 'install',
    facts: ['The prompt and the commands are filled in already.'],
    slots: pair('install', [8, 25], undefined, [
      'The prompt installs it, adds a two-line config file, and adds a one-page card to the agent’s instructions.',
      'Installing with Cargo builds it from source, so it needs Rust. With Nix it runs without installing.',
      'There are no ready-made downloads or tagged releases yet.',
      'Existing docs work as they are. You add an `{#id}` only where you want a link to point.',
    ]),
  },
  {
    title: 'Good to know',
    reader: 'Nothing here worries me.',
    anchor: 'know',
    facts: [
      'Up to four questions that would stop a careful person. Unused ones stay empty.',
      'Isn’t this a lot of upkeep? You only link what matters, and each change to a linked part has to be looked at again.',
      'Is it slow? Checking its own repo takes about 0.02 seconds: five docs and eleven source files.',
      'Does it use a model, or send anything? No. It reads files and compares hashes.',
      'Which agents does it work with? Any that can run a command. Every command has `--json`.',
      'What if I stop using it? The links are comments and frontmatter. Nothing breaks if you leave them.',
      'What does it cost? Nothing. MIT licence.',
    ],
    slots: [1, 2, 3, 4].flatMap((n): Slot[] => [
      { name: `know.${n}.title`, label: `Question ${n}`, words: [3, 12] },
      { name: `know.${n}.text`, label: `Answer ${n}`, words: [10, 30] },
    ]),
  },
  {
    title: 'Invitation to try it',
    reader: 'Oh, I can touch this.',
    slots: [
      {
        name: 'try',
        label: 'One line',
        job: 'Stands above the first section. Tells people that the addresses on the left can be pressed.',
        words: [3, 12],
        facts: ['Pressing one closes everything except that section and what it links to, as `special read --depth 1` would. The bar at the bottom shows the command and how many tokens that is.'],
      },
    ],
  },
  {
    title: 'Search result, link preview and projects list',
    reader: 'That’s worth a click.',
    slots: [
      { name: 'meta.description', label: 'Description', job: 'One plain sentence, up to 155 characters.', words: [10, 25] },
    ],
  },
];

const STYLE = `
  :root { color-scheme: light dark; --ink: light-dark(#1d1d1b, #e9e6dc); --muted: light-dark(#6b6a64, #99968c);
    --rule: light-dark(#d9d5c9, #35342f); --paper: light-dark(#f7f4ec, #161615); --field: light-dark(#fff, #1f1f1d);
    --accent: light-dark(#c42a1c, #f05141); }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--paper); color: var(--ink); font: 16px/1.55 system-ui; }
  main { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  form { padding: 40px 48px 50vh; }
  form > * { max-width: 40rem; }
  aside { position: sticky; top: 0; display: flex; flex-direction: column; height: 100vh; border-left: 1px solid var(--rule); }
  .view { flex: 1; overflow: hidden; }
  iframe { border: 0; transform-origin: 0 0; }
  h1 { margin: 0 0 24px; font-size: 26px; }
  h2 { margin: 72px 0 0; padding-top: 16px; border-top: 2px solid var(--ink); font-size: 21px; }
  dt { margin-top: 12px; font-weight: 600; }
  dd { margin: 0; }
  .reader { margin: 0 0 8px; color: var(--accent); }
  .slot { margin-top: 32px; }
  .head { display: flex; justify-content: space-between; gap: 16px; }
  .head label { font-weight: 600; }
  .count, .job, ul { color: var(--muted); font-size: 14px; }
  .count.off { color: var(--accent); }
  .job { margin: 2px 0 0; }
  ul { margin: 8px 0 0; padding-left: 18px; }
  textarea { display: block; width: 100%; margin-top: 8px; padding: 10px 12px; field-sizing: content; min-height: 46px;
    resize: vertical; border: 1px solid var(--rule); border-radius: 3px; background: var(--field); color: inherit;
    font: 17px/1.5 system-ui; }
  textarea:focus { outline: 2px solid var(--accent); outline-offset: -1px; }
  .review { margin: 8px 0 0; padding: 8px 12px; border-left: 3px solid var(--accent); white-space: pre-wrap; }
  .review button { margin-left: 8px; }
  @media (max-width: 1000px) { main { grid-template-columns: 1fr; } aside { display: none; } form { padding: 24px 20px 50vh; } }
`;

function make<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  properties: Partial<HTMLElementTagNameMap[K]> = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const element = Object.assign(document.createElement(tag), properties);
  element.append(...children);
  return element;
}

const list = (facts: string[]) => make('ul', {}, ...facts.map((fact) => make('li', {}, fact)));

export default function (doc: Doc) {
  document.title = 'Writing: the SPECial page';
  document.head.append(make('style', {}, STYLE));
  const preview = make('iframe', { src: PREVIEW, title: 'Preview' });
  const view = make('div', { className: 'view' }, preview);
  new ResizeObserver(() => {
    const scale = view.clientWidth / PREVIEW_WIDTH;
    preview.style.cssText = `width:${PREVIEW_WIDTH}px;height:${view.clientHeight / scale}px;transform:scale(${scale})`;
  }).observe(view);
  const updates: (() => void)[] = [];

  function slotField({ name, label, job, words: [fewest, most], facts }: Slot, anchor = '') {
    const field = make('textarea', { id: name, rows: 1, spellcheck: true });
    const count = make('span', { className: 'count' });
    const remark = make('span');
    const review = make('p', { className: 'review' }, remark, make('button', {
      type: 'button',
      textContent: 'Done',
      onclick: () => doc.change((draft) => delete draft.review[name]),
    }));

    const showCount = () => {
      const words = field.value.split(/\s+/).filter(Boolean).length;
      count.textContent = `${words} words, aim for ${fewest || 'up to'}${fewest ? '–' : ' '}${most}`;
      count.classList.toggle('off', words > most * 2);
    };

    let timer: number | undefined;
    const save = () => {
      if (timer === undefined) return;
      clearTimeout(timer);
      timer = undefined;
      doc.change((draft) => (draft.text[name] = field.value));
    };
    field.oninput = () => {
      showCount();
      clearTimeout(timer);
      timer = window.setTimeout(save, PAUSE);
    };
    field.onblur = save;
    window.addEventListener('pagehide', save);
    field.onfocus = () => {
      const target = `${PREVIEW}#${anchor}`;
      if (preview.src !== target) preview.src = target;
    };

    updates.push(() => {
      const text = doc.value.text[name] ?? '';
      if (timer === undefined && field.value !== text) field.value = text;
      showCount();
      remark.textContent = doc.value.review[name] ?? '';
      review.hidden = !remark.textContent;
    });

    const head = make('div', { className: 'head' }, make('label', { htmlFor: name }, label), count);
    const parts: Node[] = [head];
    if (job) parts.push(make('p', { className: 'job' }, job));
    parts.push(field, review);
    if (facts) parts.push(list(facts));
    return make('div', { className: 'slot' }, ...parts);
  }

  const strategy = STRATEGY.flatMap(([term, text]) => [make('dt', {}, term), make('dd', {}, text)]);
  const form = make('form', { onsubmit: () => false }, make('h1', {}, 'The SPECial page'), make('dl', {}, ...strategy));
  for (const { title, reader, anchor, facts, slots } of SECTIONS) {
    form.append(make('h2', {}, title), make('p', { className: 'reader' }, `Reader: “${reader}”`));
    if (facts) form.append(list(facts));
    form.append(...slots.map((slot) => slotField(slot, anchor)));
  }
  document.body.append(make('main', {}, form, make('aside', {}, view)));

  const render = () => updates.forEach((update) => update());
  doc.on(render);
  render();
}
