// 校验 .github/workflows 下两个 YAML：语法 + 关键结构断言
const fs = require('fs');
const path = require('path');
const YAML = require(path.join(process.env.TEMP, 'yamlcheck', 'node_modules', 'yaml'));

const root = process.env.REPO_ROOT || process.cwd();
const files = ['ci.yml', 'release.yml'];
let failed = 0;

function check(label, cond) {
  console.log(`  ${cond ? 'OK  ' : 'FAIL'} ${label}`);
  if (!cond) failed++;
}

for (const f of files) {
  const full = path.join(root, '.github', 'workflows', f);
  console.log(`\n=== ${f} ===`);
  const raw = fs.readFileSync(full, 'utf8');
  let doc;
  try {
    doc = YAML.parse(raw);
    console.log('  YAML 解析通过');
  } catch (e) {
    console.log('  解析失败: ' + e.message);
    failed++;
    continue;
  }

  check('有 on 触发', !!doc.on);
  check('有 jobs', !!doc.jobs);
  const jobs = doc.jobs || {};
  const jobKeys = Object.keys(jobs);
  check(`至少一个 job (${jobKeys.join(',')})`, jobKeys.length > 0);

  for (const k of jobKeys) {
    const job = jobs[k];
    check(`${k}.runs-on 存在`, !!job['runs-on']);
    check(`${k}.steps 是数组`, Array.isArray(job.steps) && job.steps.length > 0);
    if (job.strategy && job.strategy.matrix) {
      const m = job.strategy.matrix;
      const inc = m.include || [];
      check(`${k} matrix 含 2 个组合`, inc.length === 2);
      check(`${k} matrix 含 macos-latest`, inc.some((x) => x.platform === 'macos-latest'));
      check(`${k} matrix 含 windows-latest`, inc.some((x) => x.platform === 'windows-latest'));
      check(`${k} matrix target 正确`,
        inc.some((x) => x.target === 'aarch64-apple-darwin') &&
        inc.some((x) => x.target === 'x86_64-pc-windows-msvc'));
    }
  }
}

console.log(`\n${failed === 0 ? '工作流校验通过 ✅' : `有 ${failed} 项未通过 ❌`}`);
process.exit(failed === 0 ? 0 : 1);
