# Переносит файлы из OneDrive в обычные папки пользователя и удаляет OneDrive.
# Порядок важен: пока OneDrive работает, перенос файла из его папки удалил бы файл и из облака.
# Переменные ниже можно задать заранее (так скрипт проверяется на поддельных папках).
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

if (-not $targetProfile) { $targetProfile = $env:USERPROFILE }
if (-not $targetOneDrivePaths) {
    $targetOneDrivePaths = @($env:OneDrive, $env:OneDriveCommercial, $env:OneDriveConsumer, (Join-Path $targetProfile 'OneDrive'))
}
if (-not $userShellFolders) { $userShellFolders = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders' }
if (-not $shellFolders) { $shellFolders = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders' }

$script:moved = 0
$script:failed = 0

$roots = @($targetOneDrivePaths |
    Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Container) } |
    ForEach-Object { [IO.Path]::GetFullPath($_).TrimEnd('\') } |
    Sort-Object -Unique)

# Файлы «только в облаке» после удаления OneDrive открыть нельзя, поэтому с ними не начинаем.
$cloudOnly = @(foreach ($root in $roots) {
    Get-ChildItem -LiteralPath $root -Recurse -Force -File |
        Where-Object { ([int]$_.Attributes -band 0x441000) -ne 0 }
})
if ($cloudOnly.Count -gt 0) {
    Write-Output "Файлов только в облаке: $($cloudOnly.Count). Ничего не изменено."
    Write-Output 'Нажмите правой кнопкой на папку OneDrive, выберите «Всегда сохранять на этом устройстве», дождитесь загрузки и повторите.'
    exit 2
}

if (-not $skipUninstall) {
    Get-Process -Name OneDrive -ErrorAction SilentlyContinue | Stop-Process -Force
    $local = Join-Path $targetProfile 'AppData\Local\Microsoft\OneDrive'
    $candidates = @(
        (Join-Path $env:SystemRoot 'System32\OneDriveSetup.exe'),
        (Join-Path $env:SystemRoot 'SysWOW64\OneDriveSetup.exe'))
    foreach ($base in @($local, (Join-Path $env:ProgramFiles 'Microsoft OneDrive'))) {
        if (Test-Path -LiteralPath $base) {
            $candidates = @(Get-ChildItem -LiteralPath $base -Filter OneDriveSetup.exe -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }) + $candidates
        }
    }
    $setup = $candidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if ($setup) {
        $arguments = @('/uninstall')
        if ($setup.StartsWith($env:ProgramFiles)) { $arguments += '/allusers' }
        $code = (Start-Process -FilePath $setup -ArgumentList $arguments -Wait -PassThru).ExitCode
        Write-Output "Удаление OneDrive завершилось с кодом $code."
        if ($code -ne 0) {
            Write-Output 'OneDrive не удалился, файлы не трогаю.'
            exit 1
        }
    } else {
        Write-Output 'Установщик OneDrive не найден, только переношу файлы.'
    }
    Start-Sleep -Seconds 3
    if (Get-Process -Name OneDrive -ErrorAction SilentlyContinue) {
        Write-Output 'OneDrive всё ещё запущен, файлы не трогаю.'
        exit 1
    }
}

function Get-FreeName([string]$Directory, [string]$Name) {
    $candidate = Join-Path $Directory $Name
    $extension = [IO.Path]::GetExtension($Name)
    $base = if ($extension) { [IO.Path]::GetFileNameWithoutExtension($Name) } else { $Name }
    $index = 1
    while (Test-Path -LiteralPath $candidate) {
        $candidate = Join-Path $Directory "$base (из OneDrive $index)$extension"
        $index++
    }
    $candidate
}

# Переносит содержимое, ничего не перезаписывая. Пустую исходную папку убирает.
function Move-Content([string]$Source, [string]$Destination) {
    if (-not (Test-Path -LiteralPath $Source -PathType Container)) { return }
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($item in @(Get-ChildItem -LiteralPath $Source -Force)) {
        # Папку, из которой запущено само приложение, не трогаем.
        if ($appFolder -and "$appFolder\".StartsWith("$($item.FullName)\", [StringComparison]::OrdinalIgnoreCase)) {
            Write-Output "Пропущено, отсюда запущено приложение: $($item.FullName)"
            continue
        }
        try {
            Move-Item -LiteralPath $item.FullName -Destination (Get-FreeName $Destination $item.Name)
            $script:moved++
        } catch {
            $script:failed++
            Write-Output "Не удалось перенести $($item.FullName): $($_.Exception.Message)"
        }
    }
    if (@(Get-ChildItem -LiteralPath $Source -Force).Count -eq 0) {
        # Пустую папку с атрибутом «только чтение» иначе не удалить.
        try { [IO.DirectoryInfo]::new($Source).Attributes = 'Directory'; [IO.Directory]::Delete($Source) } catch {}
    }
}

# Рабочий стол, Документы и Изображения: OneDrive переносит их к себе (имена бывают и русские),
# поэтому настоящий путь берём из реестра и возвращаем на обычное место.
$folders = @(
    @{ Key = 'Desktop'; Local = 'Desktop'; Names = @('Desktop', 'Рабочий стол') },
    @{ Key = 'Personal'; Local = 'Documents'; Names = @('Documents', 'Документы') },
    @{ Key = 'My Pictures'; Local = 'Pictures'; Names = @('Pictures', 'Изображения') })
foreach ($folder in $folders) {
    $destination = Join-Path $targetProfile $folder.Local
    $current = (Get-ItemProperty -LiteralPath $userShellFolders -ErrorAction SilentlyContinue).($folder.Key)
    if ($current) { $current = [Environment]::ExpandEnvironmentVariables($current).TrimEnd('\') }
    $sources = @(foreach ($root in $roots) { foreach ($name in $folder.Names) { Join-Path $root $name } })
    $redirected = $current -and @($roots | Where-Object { "$current\".StartsWith("$_\", [StringComparison]::OrdinalIgnoreCase) }).Count -gt 0
    if ($redirected) {
        if ($roots -notcontains $current) { $sources += $current }
        Set-ItemProperty -LiteralPath $userShellFolders -Name $folder.Key -Value "%USERPROFILE%\$($folder.Local)" -Type ExpandString
        Set-ItemProperty -LiteralPath $shellFolders -Name $folder.Key -Value $destination -Type String
        New-Item -ItemType Directory -Path $destination -Force | Out-Null
        Write-Output "$($folder.Local): снова $destination"
    }
    foreach ($source in ($sources | Sort-Object -Unique)) { Move-Content $source $destination }
}

# Всё остальное из OneDrive складываем в одну папку на рабочем столе.
foreach ($root in $roots) {
    if (@(Get-ChildItem -LiteralPath $root -Force).Count -gt 0) {
        Move-Content $root (Join-Path $targetProfile 'Desktop\OneDrive files')
    } else {
        Move-Content $root $targetProfile
    }
}

Write-Output "Перенесено: $($script:moved). Ошибок: $($script:failed)."
Write-Output 'Если рабочий стол не обновился, выйдите из учётной записи и войдите снова.'
if ($script:failed -gt 0) { exit 1 }
exit 0
