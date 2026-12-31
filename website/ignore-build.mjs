// Vercel runs this before a build ("Ignored Build Step"): code 0 skips the build, code 1 lets it happen.
// Only production is built, and only if something changed that the site is made of. If in doubt, it builds.
import { spawnSync } from 'node:child_process';

/** Everything that the build reads, seen from the folder website */
const reads = ['.', '../docs', '../CONTRIBUTING.md', '../SECURITY.md', '../host/src/main.rs', '../assets/mascot.svg', '../assets/social.png'];

const git = (...args) => spawnSync('git', args, { cwd: import.meta.dirname, encoding: 'utf8' });
const end = (code, why) => {
  console.log(`${code ? 'Build' : 'Skip'}: ${why}`);
  process.exit(code);
};

const { VERCEL_ENV, VERCEL_GIT_PREVIOUS_SHA: before } = process.env;
if (VERCEL_ENV && VERCEL_ENV !== 'production') end(0, `this is a ${VERCEL_ENV} deployment, and only production is built`);
if (!before) end(1, 'there is no earlier deployment to compare with');
// Vercel fetches only the last commits
if (git('cat-file', '-e', `${before}^{commit}`).status !== 0) end(1, `the commit of the last deployment, ${before}, is not in this clone`);
if (git('rev-parse', 'HEAD').stdout.trim() === before) end(1, 'the same commit is deployed again, so somebody wants it');
if (git('diff', '--quiet', before, 'HEAD', '--', ...reads).status === 0) end(0, `nothing of the site has changed since ${before}`);
end(1, `the site has changed since ${before}`);
