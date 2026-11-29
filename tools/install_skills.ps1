$ErrorActionPreference = 'Continue'
$git = 'C:\Program Files\Git\cmd\git.exe'
$root = Join-Path $env:USERPROFILE '.config\opencode\skills'
$cache = 'D:\Messenger\_skillcache'
New-Item -ItemType Directory -Force $root | Out-Null
if (Test-Path $cache) { Remove-Item $cache -Recurse -Force }
New-Item -ItemType Directory -Force $cache | Out-Null

# repo, subpath, installed name, short description (ASCII only for PowerShell 5.1)
$skills = @(
  @('anthropics/skills','skills/frontend-design','frontend-design','UI design: type, grid, visuals'),
  @('anthropics/skills','skills/theme-factory','theme-factory','Build and tune color themes'),
  @('anthropics/skills','skills/web-artifacts-builder','web-artifacts-builder','Build web artifacts and prototypes'),
  @('anthropics/skills','skills/webapp-testing','webapp-testing','Web application and UI testing'),
  @('anthropics/skills','skills/mcp-builder','mcp-builder','Build MCP servers and tools'),
  @('anthropics/skills','skills/claude-api','claude-api','Work with the Claude API'),
  @('obra/superpowers','skills/brainstorming','brainstorming','Brainstorm and clarify before coding'),
  @('obra/superpowers','skills/writing-plans','writing-plans','Write step-by-step implementation plans'),
  @('obra/superpowers','skills/systematic-debugging','systematic-debugging','Systematic debugging of failures'),
  @('obra/superpowers','skills/test-driven-development','test-driven-development','Test-driven development'),
  @('obra/superpowers','skills/verification-before-completion','verification-before-completion','Verify work before declaring done'),
  @('obra/superpowers','skills/using-git-worktrees','using-git-worktrees','Work with git worktrees'),
  @('obra/superpowers','skills/finishing-a-development-branch','finishing-a-development-branch','Finish a branch: merge, PR, cleanup'),
  @('obra/superpowers','skills/requesting-code-review','requesting-code-review','Request a code review with context'),
  @('obra/superpowers','skills/receiving-code-review','receiving-code-review','Handle code review feedback'),
  @('addyosmani/agent-skills','skills/frontend-ui-engineering','frontend-ui-engineering','Frontend UI engineering and components'),
  @('addyosmani/agent-skills','skills/accessibility-engineering','accessibility-engineering','Accessibility engineering'),
  @('addyosmani/agent-skills','skills/browser-testing-with-devtools','browser-testing-with-devtools','Browser testing with DevTools'),
  @('addyosmani/agent-skills','skills/code-simplification','code-simplification','Simplify code without changing behavior'),
  @('addyosmani/agent-skills','skills/incremental-implementation','incremental-implementation','Incremental implementation with checks'),
  @('addyosmani/agent-skills','skills/git-workflow-and-versioning','git-workflow-and-versioning','Git workflow and versioning'),
  @('addyosmani/agent-skills','skills/api-and-interface-design','api-and-interface-design','Design APIs and interfaces'),
  @('addyosmani/agent-skills','skills/security-and-hardening','security-and-hardening','Security and hardening'),
  @('addyosmani/agent-skills','skills/ci-cd-and-automation','ci-cd-and-automation','CI/CD and build automation'),
  @('addyosmani/agent-skills','skills/observability-and-instrumentation','observability-and-instrumentation','Logs, metrics and observability'),
  @('vercel-labs/agent-browser','skills/agent-browser','agent-browser','Browser control, screenshots and E2E'),
  @('vercel-labs/agent-skills','skills/web-design-guidelines','web-design-guidelines','Web design rules and visual critique'),
  @('vercel-labs/skills','skills/find-skills','find-skills','Find the right skill for a task'),
  @('upstash/context7','skills/context7-cli','context7-cli','Up-to-date library docs via CLI'),
  @('upstash/context7','skills/find-docs','find-docs','Find official documentation')
)

$repos = $skills | ForEach-Object { $_[0] } | Sort-Object -Unique
foreach ($repo in $repos) {
  $dir = Join-Path $cache ($repo -replace '/', '__')
  Write-Output ("clone " + $repo)
  & $git clone --depth 1 --filter=blob:none --sparse "https://github.com/$repo.git" $dir 2>&1 | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "clone failed: $repo" }
  $paths = @($skills | Where-Object { $_[0] -eq $repo } | ForEach-Object { $_[1] })
  Push-Location $dir
  & $git sparse-checkout init --cone 2>&1 | Out-Null
  & $git sparse-checkout set @paths 2>&1 | Out-Null
  Pop-Location
}

$ok = 0
$failed = @()
foreach ($s in $skills) {
  $repo = $s[0]; $sub = $s[1]; $name = $s[2]; $desc = $s[3]
  $src = Join-Path (Join-Path $cache ($repo -replace '/', '__')) $sub
  $dst = Join-Path $root $name
  if (-not (Test-Path (Join-Path $src 'SKILL.md'))) { $failed += "$name (no SKILL.md)"; continue }
  if (Test-Path $dst) { Remove-Item $dst -Recurse -Force }
  Copy-Item $src $dst -Recurse -Force
  if (Test-Path (Join-Path $dst 'SKILL.md')) {
    $ok++
    Write-Output ("OK  @" + $name + " - " + $desc)
  } else {
    $failed += "$name (copy failed)"
  }
}

Write-Output ("TOTAL installed: " + $ok + " of " + $skills.Count)
if ($failed.Count -gt 0) { Write-Output ("SKIPPED: " + ($failed -join '; ')) }

$unslop = Get-ChildItem $root -Recurse -Filter SKILL.md -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*unslop*' }
if ($unslop) { Write-Output "OK  @unslop - installed earlier" }

Remove-Item $cache -Recurse -Force
