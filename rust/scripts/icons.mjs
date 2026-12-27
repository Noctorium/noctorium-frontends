// Writes client/src/desktop/icon_paths.rs and slint/ui/icons.slint: every icon the Rust and Slint windows draw, in the sets Noctorium offers. Standard, Rounded, Outlined,
// Sharp, Filled and Two-tone are Material Icons (Apache 2.0), the same the Kotlin app draws; Line is Lucide (ISC) in
// thin strokes. The packages are the web player's, so give its folder:
//
//   node scripts/icons.mjs <the Noctorium-Web-Player folder>
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const modules = join(process.argv[2], 'node_modules');
// The name here, Material's, and Lucide's.
const icons = `
Play play_arrow play | Pause pause pause | Stop stop square | Previous skip_previous skip-back | Next skip_next skip-forward
Shuffle shuffle shuffle | Repeat repeat repeat | RepeatOne repeat_one repeat-1 | Heart favorite_border heart | HeartFilled favorite heart
Queue queue_music list-music | Lyrics lyrics mic-vocal | Volume volume_up volume-2 | VolumeLow volume_down volume-1 | Mute volume_off volume-x
Plus add plus | Minus remove minus | Home home house | Search search search | Link link link | Library library_music library
Downloads download_for_offline circle-arrow-down | NowPlaying graphic_eq audio-lines | Connect devices monitor-smartphone | Settings settings settings
Download download download | AddToPlaylist playlist_add list-plus | Mini picture_in_picture_alt picture-in-picture-2 | Sleep bedtime moon
Speed speed gauge | Account account_circle circle-user-round | Radio radio radio | More more_vert ellipsis-vertical | Refresh refresh refresh-cw
Pin push_pin pin | Close close x | Back arrow_back arrow-left | Infinity all_inclusive infinity | Panel view_sidebar panel-right | Tune tune sliders-horizontal
Expand open_in_full maximize-2 | Check check check | Delete delete trash-2 | Edit edit pencil | Note music_note music-2 | Person person user
PersonAdd person_add user-plus | People group users | Phone smartphone smartphone | Computer computer monitor | Tv tv tv | Car directions_car car
Grip drag_indicator grip-vertical | ChevronDown expand_more chevron-down | ChevronUp expand_less chevron-up | ChevronRight chevron_right chevron-right
Album album disc-3 | OpenNew open_in_new external-link | Boost keyboard_double_arrow_up chevrons-up | NotForRadio thumb_down thumbs-down | Save save save
Insights insights chart-line | Sparkle auto_awesome sparkles | Palette palette palette | PlayNext queue_play_next list-start | Info info info
`.trim().split(/[|\n]/).map((s) => s.trim().split(' '));

const lib = join(modules, 'lucide-react/dist/esm/icons');
const quote = (s) => `r##"${s}"##`;
function lucide(name) {
  const file = join(lib, `${name}.mjs`);
  if (!existsSync(file)) throw new Error(`Lucide has no ${name}`);
  const text = readFileSync(file, 'utf8');
  const nodes = [...text.matchAll(/\[\s*"(path|circle|rect|line|polyline|polygon|ellipse)",\s*(\{[\s\S]*?\})\s*\]/g)];
  // An icon renamed since is a file that only points at the new one.
  const renamed = text.match(/from '\.\/([\w-]+)\.mjs'/)?.[1];
  if (!nodes.length && renamed) return lucide(renamed);
  if (!nodes.length) throw new Error(`nothing drawn in ${name}`);
  return nodes.map(([, tag, attributes]) => {
    const given = [...attributes.matchAll(/(\w+):\s*"([^"]*)"/g)].filter(([, k]) => k !== 'key');
    return `<${tag} ${given.map(([, k, v]) => `${k}="${v}"`).join(' ')}/>`;
  }).join('');
}

const sets = { FILLED: 'filled', ROUNDED: 'round', OUTLINED: 'outlined', SHARP: 'sharp', TWO_TONE: 'two-tone' };
let out = `//! Written by scripts/icons.mjs; not edited by hand. Material Icons (c) Google, Apache License 2.0; Lucide, ISC License.

/// Every icon this window draws; its place here is its place in each set below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
${icons.map(([name]) => `    ${name},`).join('\n')}
}

pub const COUNT: usize = ${icons.length};
`;
for (const [set, folder] of Object.entries(sets)) {
  const drawn = icons.map(([, material]) => readFileSync(join(modules, '@material-design-icons/svg', folder, `${material}.svg`), 'utf8').trim().replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, ''));
  out += `\npub const ${set}: [&str; COUNT] = [\n${drawn.map((d) => `    ${quote(d)},`).join('\n')}\n];\n`;
}
const lines = icons.map(([name, , line]) =>
  `<g fill="${name === 'HeartFilled' ? '#fff' : 'none'}" stroke="#fff" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">${lucide(line)}</g>`);
out += `\npub const LINE: [&str; COUNT] = [\n${lines.map((d) => `    ${quote(d)},`).join('\n')}\n];\n`;
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../client/src/desktop/icon_paths.rs'), out);
const dashed = (name) => name.replace(/(?<!^)[A-Z]/g, (c) => `-${c}`).toLowerCase();
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../slint/ui/icons.slint'), `// Written by rust/scripts/icons.mjs; not edited by hand. An icon is known by its place in the client crate's list.

export global I {
${icons.map(([name], i) => `    out property <int> ${dashed(name)}: ${i};`).join('\n')}
}
`);
console.log(`${icons.length} icons`);
