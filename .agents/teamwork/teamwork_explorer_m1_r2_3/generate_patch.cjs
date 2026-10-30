const fs = require('fs');
const { execSync } = require('child_process');

// Use git diff --no-index
try {
  const diff = execSync(
    'git diff --no-index web/src/components/VideoPlayerModal.vue .agents/teamwork/teamwork_explorer_m1_r2_3/proposed_VideoPlayerModal.vue',
    { encoding: 'utf-8' }
  );
  fs.writeFileSync('.agents/teamwork/teamwork_explorer_m1_r2_3/proposed_VideoPlayerModal.patch', diff, 'utf-8');
  console.log('Diff generated (length: ' + diff.length + ')');
} catch (e) {
  // git diff returns exit code 1 when there are differences!
  if (e.stdout) {
    fs.writeFileSync('.agents/teamwork/teamwork_explorer_m1_r2_3/proposed_VideoPlayerModal.patch', e.stdout, 'utf-8');
    console.log('Diff generated via stdout (length: ' + e.stdout.length + ')');
  } else {
    console.error('Error generating diff:', e);
  }
}
