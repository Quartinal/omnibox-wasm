import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { OmniboxEngine, initSync } from '../pkg/omnibox_wasm.js';

const history = [
  { url: 'https://github.com/rust-lang/rust', title: 'The Rust Programming Language',
    typed_count: 12, visit_count: 85, days_since_last_visit: 0.5 },
  { url: 'https://docs.rs/tokio/latest/tokio/', title: 'tokio — Async runtime for Rust',
    typed_count: 4, visit_count: 30, days_since_last_visit: 1.2 },
  { url: 'https://crates.io/crates/serde', title: 'serde — Rust serialization framework',
    typed_count: 2, visit_count: 18, days_since_last_visit: 3.0 },
  { url: 'https://doc.rust-lang.org/std/', title: 'Rust Standard Library',
    typed_count: 7, visit_count: 55, days_since_last_visit: 0.1 },
  { url: 'https://news.ycombinator.com', title: 'Hacker News',
    typed_count: 9, visit_count: 200, days_since_last_visit: 0.05 },
];

initSync(readFileSync('../pkg/omnibox_wasm_bg.wasm'));

const engine = new OmniboxEngine(JSON.stringify(history), '[]');
console.log(`engine ready (${engine.history_size()} entries)`);

const server = createServer((req, res) => {
  const url    = new URL(req.url, 'http://localhost');
  const query  = url.searchParams.get('q') ?? '';
  const limit  = Math.min(parseInt(url.searchParams.get('n') ?? '8', 10), 8);

  if (url.pathname !== '/suggest') {
    res.writeHead(404);
    return res.end(JSON.stringify({ error: 'not found' }));
  }

  const matches = JSON.parse(engine.query(query, limit));
  const classification = JSON.parse(engine.classify_input(query));

  res.writeHead(200, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify({ query, classification, matches }, null, 2));
});

server.listen(3000, () => {
  console.log('listening on http://localhost:3000');
  console.log('try: curl "http://localhost:3000/suggest?q=rust"');
});

process.on('exit', () => engine.free());
