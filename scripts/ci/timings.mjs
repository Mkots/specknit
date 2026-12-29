// Compare completed first attempts with the same set of jobs. Needs gh.
import { execFileSync } from 'node:child_process';

function api(path) {
  return JSON.parse(execFileSync('gh', ['api', 'repos/{owner}/{repo}/actions/' + path]));
}

const seconds = (start, end) => (Date.parse(end) - Date.parse(start)) / 1000;
function measure(id) {
  const run = api('runs/' + id);
  if (run.run_attempt !== 1 || run.conclusion !== 'success') throw Error('Expected a successful first attempt');
  const { jobs, total_count } = api('runs/' + id + '/jobs?per_page=100');
  const active = jobs.filter(job => job.conclusion === 'success').sort((a, b) => a.started_at.localeCompare(b.started_at));
  const ci = active.find(job => job.name === 'ci');
  if (!ci || jobs.length !== total_count) throw Error('Incomplete CI run');
  const cache = active.flatMap(job => job.steps).filter(step => step.conclusion === 'success' && step.name.includes('actions/cache'));
  const sum = rows => rows.reduce((total, row) => total + seconds(row.started_at, row.completed_at), 0);
  return {
    url: run.html_url,
    jobs: active.map(job => job.name).sort().join(', '),
    queue: seconds(run.created_at, active[0].started_at),
    elapsed: seconds(active[0].started_at, ci.completed_at),
    runnerMinutes: sum(active) / 60,
    cacheSeconds: sum(cache),
  };
}

const rows = process.argv.slice(2).map(measure);
if (!rows.length || new Set(rows.map(row => row.jobs)).size !== 1) throw Error('Supply comparable CI run IDs');
console.log(rows[0].jobs);
for (const row of rows) console.log(row.url, row.elapsed, 's');
console.log('n =', rows.length);
for (const key of ['queue', 'elapsed', 'runnerMinutes', 'cacheSeconds']) {
  const values = rows.map(row => row[key]).sort((a, b) => a - b);
  const median = (values[Math.floor((rows.length - 1) / 2)] + values[Math.floor(rows.length / 2)]) / 2;
  console.log(key, 'median', median.toFixed(2), 'p95', values[Math.ceil(rows.length * 0.95) - 1].toFixed(2));
}
