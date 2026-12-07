# Installs capsa tools from the newest release of each tool.
# Usage: .\install.ps1 [acies pons census all]   (default: all)
#        .\install.ps1 -Uninstall <acies|pons|census|all>
# Env: CAPSA_INSTALL_DIR (default %USERPROFILE%\.local\bin), CAPSA_INSTALL_SCOPE=user|system,
#      CAPSA_NO_SKILL=1 skips `acies self skill --install` and keeps the skill on -Uninstall,
#      GITHUB_TOKEN (else `gh auth token`), sent when available to lift the API rate limit.
param([string[]]$Tools, [switch]$Uninstall)

$ErrorActionPreference = "Stop"

$Repo = "LuMiSxh/capsa"
$Api = "https://api.github.com/repos/$Repo"
$InstallDir = if ($env:CAPSA_INSTALL_DIR) { $env:CAPSA_INSTALL_DIR } else { "$env:USERPROFILE\.local\bin" }
$Target = "x86_64-pc-windows-msvc"
# Choose with $env:CAPSA_INSTALL_SCOPE = "user" (default, no admin needed) or "system"
# (all users, needs an elevated shell).
$EnvTarget = if ($env:CAPSA_INSTALL_SCOPE -ieq "system") { "Machine" } else { "User" }
$Token = $null

function Main {
    if (-not $Tools) {
        if ($Uninstall) { throw "usage: install.ps1 -Uninstall <acies|pons|census|all>" }
        $Tools = @("all")
    }
    $selected = @()
    foreach ($t in $Tools) {
        switch ($t.ToLower()) {
            "all"   { $selected += "acies", "pons", "census" }
            "acies" { $selected += "acies" }
            "pons"  { $selected += "pons" }
            "census" { $selected += "census" }
            default { throw "unknown tool: $t (use acies, pons, census or all)" }
        }
    }

    if ($Uninstall) {
        foreach ($tool in ($selected | Select-Object -Unique)) {
            Uninstall-Tool $tool
        }
        return
    }

    $script:Token = Get-Token
    foreach ($tool in ($selected | Select-Object -Unique)) {
        Install-Tool $tool
    }
    Add-ToPath
}

function Install-Tool([string]$Tool) {
    try {
        $tag = Get-LatestTag $Tool
    } catch {
        $tag = $null
    }
    if (-not $tag) {
        throw "no $Tool release found in $Repo, or GitHub denied the request (rate limit: set GITHUB_TOKEN or run gh auth login)"
    }

    $asset = "$Tool-$Target.zip"
    $release = Invoke-Api "$Api/releases/tags/$tag" "application/vnd.github+json" | ConvertFrom-Json
    $archive = $release.assets | Where-Object { $_.name -eq $asset } | Select-Object -First 1
    $sums = $release.assets | Where-Object { $_.name -eq "$asset.sha256" } | Select-Object -First 1
    if (-not $archive -or -not $sums) { throw "release $tag has no asset $asset" }
    $archiveUrl = $archive.url
    $sumUrl = $sums.url

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zipPath = Join-Path $tmp $asset
        $sumPath = Join-Path $tmp "$asset.sha256"
        Write-Host "downloading $Tool $tag for $Target..."
        Invoke-Api $archiveUrl "application/octet-stream" $zipPath | Out-Null
        Invoke-Api $sumUrl "application/octet-stream" $sumPath | Out-Null

        $expected = ((Get-Content $sumPath -Raw).Trim() -split '\s+')[0].ToLower()
        $actual = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
        if ($expected -ne $actual) { throw "SHA-256 mismatch for ${asset}: expected $expected, got $actual" }

        Expand-Archive -Path $zipPath -DestinationPath $tmp -Force
        if (-not (Test-Path $InstallDir)) {
            New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        }
        Copy-Item (Join-Path $tmp "$Tool.exe") (Join-Path $InstallDir "$Tool.exe") -Force
        Write-Host "installed $Tool $tag to $InstallDir\$Tool.exe"

        # Installs the agent skill for every harness acies supports.
        if (-not $env:CAPSA_NO_SKILL -and $Tool -eq "acies") {
            & (Join-Path $InstallDir "acies.exe") self skill --install --target all
        }
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Removes the binary from $InstallDir and, for acies, the skill the installer wrote.
# Only a regular file named exactly like the tool is removed; a link or directory aborts.
function Uninstall-Tool([string]$Tool) {
    $path = Join-Path $InstallDir "$Tool.exe"
    $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if ($item) {
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "refusing to remove ${path}: not a regular file"
        }
        Remove-Item -LiteralPath $path -Force
        Write-Host "removed $path"
    } else {
        Write-Host "$Tool is not installed in $InstallDir"
    }

    # The installer writes the skill for every harness; CAPSA_NO_SKILL keeps it.
    if (-not $env:CAPSA_NO_SKILL -and $Tool -eq "acies") {
        Remove-AciesSkill
    }
}

function Claude-Dir {
    if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE ".claude" }
}

function Opencode-Dir {
    if ($env:OPENCODE_CONFIG_DIR) { $env:OPENCODE_CONFIG_DIR }
    elseif ($env:XDG_CONFIG_HOME) { Join-Path $env:XDG_CONFIG_HOME "opencode" }
    else { Join-Path $env:USERPROFILE ".config\opencode" }
}

# Removes the files acies wrote, then the directories that are left empty.
function Remove-AciesSkill {
    Remove-SkillFiles (Join-Path (Claude-Dir) "skills\acies")
    Remove-SkillFiles (Join-Path $env:USERPROFILE ".agents\skills\acies")
    Remove-SkillFiles (Join-Path (Opencode-Dir) "skills\acies")
    $plugin = Join-Path (Opencode-Dir) "plugins\acies.ts"
    if (Test-Path -LiteralPath $plugin -PathType Leaf) {
        Remove-Item -LiteralPath $plugin -Force
        Write-Host "removed $plugin"
    }
}

# Removes the acies files from one skill directory, then the directory when empty.
function Remove-SkillFiles([string]$Dir) {
    foreach ($name in @("SKILL.md", "CORE.md", "INJECT.md", ".capsa-files")) {
        $file = Join-Path $Dir $name
        $item = Get-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
        if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "refusing to remove ${file}: symbolic link"
        }
        if ($item -and -not $item.PSIsContainer) {
            Remove-Item -LiteralPath $file -Force
            Write-Host "removed $file"
        }
    }
    $dirItem = Get-Item -LiteralPath $Dir -Force -ErrorAction SilentlyContinue
    if ($dirItem -and $dirItem.PSIsContainer -and -not (Get-ChildItem -LiteralPath $Dir -Force)) {
        Remove-Item -LiteralPath $Dir -Force
        Write-Host "removed $Dir"
    }
}

# Prints the tag of the newest <Tool>-v* release, paging until one is found.
function Get-LatestTag([string]$Tool) {
    for ($page = 1; $page -le 10; $page++) {
        # No @() wrap: Windows PowerShell 5.1 emits a JSON array as one pipeline object,
        # so @() would nest it; plain assignment yields the array in both 5.1 and 7.
        $releases = Invoke-Api "$Api/releases?per_page=100&page=$page" "application/vnd.github+json" | ConvertFrom-Json
        if ($releases.Count -eq 0) { return $null }
        $hit = $releases | Where-Object { $_.tag_name -like "$Tool-v*" } | Select-Object -First 1
        if ($hit) { return $hit.tag_name }
    }
    return $null
}

# curl.exe ships with Windows 10 1803+ and drops the token when the asset download
# redirects to storage. The token goes through curl's config on stdin (-K -), so it
# stays out of the process list. curl runs through Process instead of a PowerShell
# pipe: Windows PowerShell 5.1 prefixes piped stdin with a BOM under a UTF-8
# $OutputEncoding, and relaying the pipe can stall or cut the connection.
function Invoke-Api([string]$Url, [string]$Accept, [string]$OutFile) {
    $curlArgs = @("-K", "-", "-fsSL", "-H", "Accept: $Accept")
    if ($OutFile) { $curlArgs += @("-o", $OutFile) }
    $curlArgs += $Url
    $psi = New-Object System.Diagnostics.ProcessStartInfo "curl.exe"
    $psi.Arguments = ($curlArgs | ForEach-Object { "`"$_`"" }) -join " "
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.StandardOutputEncoding = New-Object System.Text.UTF8Encoding $false
    $proc = [System.Diagnostics.Process]::Start($psi)
    if ($Token) {
        $config = [Text.Encoding]::ASCII.GetBytes("header = `"Authorization: Bearer $Token`"`n")
        $proc.StandardInput.BaseStream.Write($config, 0, $config.Length)
    }
    $proc.StandardInput.Close()
    $body = $proc.StandardOutput.ReadToEnd()
    $proc.WaitForExit()
    if ($proc.ExitCode -ne 0) { throw "GitHub request failed: $Url" }
    return $body
}

function Get-Token {
    if ($env:GITHUB_TOKEN) { return $env:GITHUB_TOKEN }
    if (Get-Command gh -ErrorAction SilentlyContinue) {
        $token = & gh auth token 2>$null
        if ($LASTEXITCODE -eq 0 -and $token) { return "$token".Trim() }
    }
    return $null
}

# Adds $InstallDir to the user (default) or machine PATH.
function Add-ToPath {
    $existingPath = [Environment]::GetEnvironmentVariable("Path", $EnvTarget)
    if ($existingPath -like "*$InstallDir*") { return }

    try {
        [Environment]::SetEnvironmentVariable("Path", "$InstallDir;$existingPath", $EnvTarget)
        $env:Path = "$InstallDir;$env:Path"
        Write-Host "added $InstallDir to $EnvTarget PATH (open a new terminal to use it there)"
    } catch {
        Write-Host "could not update $EnvTarget PATH ($($_.Exception.Message))"
        if ($EnvTarget -eq "Machine") {
            Write-Host "system-wide install needs an elevated (Administrator) shell, re-run there, or add manually:"
        } else {
            Write-Host "add manually:"
        }
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', `"$InstallDir;`$env:Path`", '$EnvTarget')"
    }
}

Main
