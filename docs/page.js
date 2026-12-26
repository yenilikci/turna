import { OUTPUT } from './flock.js';

const PACKAGES = Object.keys(OUTPUT);
const APPS = ['app', 'site'];
const $ = (id) => document.getElementById(id);
const flock = $('flock');
const wide = matchMedia('(min-width: 62.01rem)');

/** The steps of the release and the apps, from what turna prints. */
function read(output) {
  const [released, used = ''] = output.split('Only use it');
  const steps = [];
  for (const [, number, name] of released.matchAll(/^ {2}(?:(\d+)\.| {2}) +@acme\/(\S+)/gm)) {
    if (number) steps.push([]);
    steps.at(-1).push(name);
  }
  return { steps, apps: APPS.filter((name) => new RegExp(`^ +${name} `, 'm').test(used)) };
}

const birds = new Map([...PACKAGES, ...APPS].map((name, index) => {
  const isApp = APPS.includes(name);
  const bird = document.createElement(isApp ? 'div' : 'button');
  if (!isApp) {
    bird.type = 'button';
    bird.addEventListener('click', () => lead(name));
  }
  bird.style.setProperty('--delay', `${-0.37 * index}s`);
  const label = document.createElement('span');
  label.className = 'label';
  bird.append($('flying').content.cloneNode(true), $('standing').content.cloneNode(true), label);
  flock.append(bird);
  return [name, bird];
}));

let leader = 'tokens';

function place(name, x, y, size, state, text = name) {
  const bird = birds.get(name);
  bird.className = `bird ${state}`;
  bird.style.setProperty('--size', size);
  bird.style.transform = `translate(${Math.round(x * flock.clientWidth)}px, ${Math.round(y * flock.clientHeight)}px)`;
  bird.querySelector('.label').textContent = text;
  if (bird.type) bird.setAttribute('aria-pressed', name === leader);
}

/** The leader in front, and one row of the V for each step of the release. */
function arrange() {
  const { steps, apps } = read(OUTPUT[leader]);
  const sky = wide.matches
    ? { x: 0.885, y: 0.36, back: 0.135, side: 0.125, size: 1, ground: 0.93, rest: 0.93, from: 0.47, to: 0.72, apps: [0.83, 0.93] }
    : { x: 0.76, y: 0.36, back: 0.235, side: 0.115, size: 0.72, ground: 0.955, rest: 0.9, from: 0.09, to: apps.length > 1 ? 0.45 : 0.68, apps: [0.62, 0.86] };
  place(leader, sky.x, sky.y, sky.size * 1.3, 'is-flying is-leader');
  steps.forEach((step, index) => {
    const row = index + 1;
    step.forEach((name, at) => {
      place(name, sky.x - sky.back * row, sky.y + (at % 2 ? 1 : -1) * sky.side * row, sky.size, 'is-flying', `${row}. ${name}`);
    });
  });
  const flying = new Set([leader, ...steps.flat()]);
  const resting = [...birds.keys()].filter((name) => !flying.has(name) && !apps.includes(name));
  apps.forEach((name, at) => place(name, sky.apps[at + 2 - apps.length], sky.ground, sky.size * 1.1, 'is-standing is-waiting'));
  resting.forEach((name, at) => {
    const share = resting.length > 1 ? at / (resting.length - 1) : 0.5;
    place(name, sky.from + (sky.to - sky.from) * share, sky.rest - 0.05 * (at % 2), sky.size * 0.8, 'is-standing is-resting');
  });
  return { steps, apps };
}

const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six'];
const count = (amount, word) => `${NUMBERS[amount]} ${word}${amount === 1 ? '' : 's'}`;

function lead(name) {
  leader = name;
  const { steps, apps } = arrange();
  const packages = steps.flat().length;
  $('typed').textContent = `turna impact ${name}`;
  $('output').textContent = OUTPUT[name];
  $('summary').textContent = `${name} moves ${packages ? `${count(packages, 'package')} and ` : 'only '}${count(apps.length, 'app')}`;
}

$('watcher').append($('standing').content.cloneNode(true));
lead(leader);
// The flock arrives from the left.
for (const bird of birds.values()) {
  if (bird.classList.contains('is-flying')) bird.style.transform += ` translateX(${-flock.clientWidth}px)`;
}
flock.getBoundingClientRect();
flock.classList.add('is-ready');
new ResizeObserver(arrange).observe(flock);

$('hint').hidden = false;
$('pause').addEventListener('click', ({ target }) => {
  target.textContent = document.body.classList.toggle('is-paused') ? 'Play' : 'Pause';
});

for (const button of document.querySelectorAll('[data-ask]:not(pre)')) {
  button.addEventListener('click', () => {
    $('status').dataset.ask = button.dataset.ask;
    for (const other of button.parentElement.children) other.setAttribute('aria-pressed', other === button);
  });
}

for (const copy of document.querySelectorAll('[data-copy]')) {
  copy.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(copy.dataset.copy);
      copy.textContent = 'Copied';
    } catch {
      copy.textContent = 'Select it';
      getSelection().selectAllChildren(copy.previousElementSibling);
    }
    setTimeout(() => { copy.textContent = 'Copy'; }, 2000);
  });
}
