<#
.SYNOPSIS
    Acceptance test for the MathType Rs Word add-in.

.DESCRIPTION
    Builds the add-in, registers it for the current user, drives a hidden Word through COM, and
    prints a PASS or FAIL summary:

      1. cargo build -p mathtype-word-addin --release, with no warnings
      2. install.ps1
      3. a hidden Word with a blank document holding \frac{a}{b} in the selection
      4. COMAddIns("MathTypeRs.Addin").Connect must be true, and Object.ConvertSelectionToEquation()
         must run
      5. the document must hold exactly one equation
      6. Object.ConvertSelectionToLatex() must put \frac{a}{b} back as document text
      7. TeXToggle and ExportSelectionPng must work too
      8. an embedded equation object is inserted and set in the body size
      9. the numbered-equation commands write their SEQ and REF fields
     10. copying an embedded equation and pasting it must produce a native Word equation
     11. the document must save, close and reopen with the equation still in it
     12. the four insert commands work with only a caret: empty inline and display equations open
         an empty editor, and empty numbered equations are written
     13. Word closes, uninstall.ps1 runs

    The script always cleans up: Word is closed and the add-in unregistered even when a check
    fails.

.PARAMETER Installed
    Exercise an add-in that is already installed and registered by the release installer instead
    of building and registering the checkout. install.ps1 and uninstall.ps1 are not run, so the
    installed registration is left exactly as it was found.

.PARAMETER InstallDir
    Installation directory to check with -Installed, for example C:\Program Files\mathtype-rs.
#>
[CmdletBinding()]
param(
    [switch] $Installed,
    [string] $InstallDir = ''
)

$ErrorActionPreference = 'Stop'

$progId = 'MathTypeRs.Addin'
$here = $PSScriptRoot
$latex = '\frac{a}{b}'
$addinKey = "HKCU:\Software\Microsoft\Office\Word\Addins\$progId"

# The add-in chooses its ribbon from the locale environment variables first and the Windows
# UI language second (apps/i18n/src/lib.rs), so the check reads the same language. It then
# takes the first group label from the ribbon resource next to this script, so a label change
# in the XML does not turn into a false failure here.
function Get-RibbonLanguage {
    foreach ($name in 'LC_ALL', 'LC_MESSAGES', 'LANG') {
        $value = [Environment]::GetEnvironmentVariable($name)
        if (-not $value) { continue }
        $primary = ($value -split '[._@-]')[0]
        if ($primary -eq 'zh') { return 'zh-CN' }
        return 'en-US'
    }
    $name = ''
    try { $name = (Get-UICulture).Name } catch { $name = '' }
    if ($name -and $name.ToLower().StartsWith('zh')) { return 'zh-CN' }
    return 'en-US'
}
$ribbonLanguage = Get-RibbonLanguage
$ribbonResource = Join-Path $here ('ribbon.' + $ribbonLanguage + '.xml')
$ribbonGroup = ''
if (Test-Path -LiteralPath $ribbonResource) {
    try {
        $ribbonXml = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $ribbonResource)
        $groupNode = $ribbonXml.SelectSingleNode("//*[local-name()='group']")
        if ($null -ne $groupNode) { $ribbonGroup = [string]$groupNode.label }
    } catch {
        Write-Host ("could not read the ribbon resource: " + $_.Exception.Message)
    }
}

if ($Installed) {
    if (-not $InstallDir) { throw '-Installed needs -InstallDir' }
    if (-not (Test-Path -LiteralPath $InstallDir)) { throw "the installation directory does not exist: $InstallDir" }
    $InstallDir = (Resolve-Path -LiteralPath $InstallDir).Path
}

$checks = New-Object System.Collections.Generic.List[object]

# Records one check and prints it as it happens, so the transcript shows the real observations.
function Test-It {
    param([string] $Name, [bool] $Ok, [string] $Detail = '')
    $checks.Add([pscustomobject]@{ Name = $Name; Ok = $Ok; Detail = $Detail }) | Out-Null
    $line = if ($Ok) { "[ok]   $Name" } else { "[FAIL] $Name" }
    if ($Detail) { $line += " -- $Detail" }
    Write-Host $line
}

# The code points of a string, so the observed document text is unambiguous in any console.
function Format-Codes {
    param([string] $Text)
    ($Text.ToCharArray() | ForEach-Object { '{0:X4}' -f [int]$_ }) -join ' '
}

# Replaces the document's text with `$Text` and selects it, leaving the paragraph mark out.
function Set-SelectedText {
    param($Document, [string] $Text)
    $range = $Document.Content
    $range.End = $range.End - 1
    $range.Text = $Text
    $range.Select()
    return $range
}

$word = $null
$document = $null
$exported = $null
$docx = $null
$pastedNative = $false

Write-Host '--- 1. build ---'
if ($Installed) {
    $library = Join-Path $InstallDir 'mathtype-rs-word-addin.dll'
    $images = Join-Path $InstallDir 'images'
    Test-It 'the installed add-in library exists' (Test-Path -LiteralPath $library) $library
    Test-It 'the installed ribbon images exist' (Test-Path -LiteralPath $images) $images
} else {
    # cargo writes its progress and its warnings to stderr, which PowerShell turns into error
    # records; they are captured rather than raised so the transcript shows what the build said.
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $buildText = (& cargo build -p mathtype-word-addin --release 2>&1 | ForEach-Object { "$_" } | Out-String)
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = $previousPreference
    Write-Host $buildText.Trim()
    Test-It 'cargo build -p mathtype-word-addin --release succeeded' ($buildExit -eq 0) "exit code $buildExit"
    Test-It 'the build reports no warnings' (-not ($buildText -match 'warning')) ''
}

Write-Host '--- 2. install ---'
if ($Installed) {
    Write-Host "using the registration the installer wrote for $InstallDir"
} else {
    & (Join-Path $here 'install.ps1') | Out-Host
}
Test-It 'the add-in is registered for Word' (Test-Path -LiteralPath $addinKey) $addinKey

try {
    Write-Host '--- 3. Word ---'
    # Word is started once, at connect time, and an add-in is only loaded by a Word that starts
    # after it is registered. Creating a Word while one is already running attaches to that older
    # process, which would exercise a stale copy of the add-in or none at all, so the run stops
    # instead of reporting a result that is not about the build under test.
    $running = @(Get-Process WINWORD -ErrorAction SilentlyContinue)
    if ($running.Count -gt 0) {
        Test-It 'no other Word instance is running' $false ("Word is already running (pid " + ($running.Id -join ', ') + "); close it and run this script again")
        throw 'another Word instance is running'
    }

    $word = New-Object -ComObject Word.Application
    $word.Visible = $false
    $word.DisplayAlerts = 0
    Write-Host ("Word " + $word.Version)
    $document = $word.Documents.Add()
    Set-SelectedText $document $latex | Out-Null
    Test-It 'the selection holds the LaTeX' ($word.Selection.Text -eq $latex) ("selection=[" + $word.Selection.Text + "]")

    $addin = $word.COMAddIns.Item($progId)
    Test-It 'Word knows the add-in' ($null -ne $addin) ''
    Test-It 'the add-in connected itself' ($addin.Connect -eq $true) ("Connect=" + $addin.Connect)

    $addinObject = $addin.Object
    Test-It 'COMAddIn.Object hands back the add-in' ($null -ne $addinObject) ("type=" + $(if ($null -ne $addinObject) { $addinObject.GetType().Name } else { 'nothing' }))
    Test-It 'the ribbon markup is readable' ($null -ne $addinObject -and $ribbonGroup -and $addinObject.GetCustomUI('Microsoft.Word.Document').Contains($ribbonGroup)) "language=$ribbonLanguage group=$ribbonGroup"

    Write-Host '--- 4. selection -> equation ---'
    $message = $addinObject.ConvertSelectionToEquation()
    Write-Host ("message: " + $message)
    Test-It 'the document holds one equation' ($document.OMaths.Count -eq 1) ("OMaths.Count=" + $document.OMaths.Count)
    $equationText = $document.OMaths.Item(1).Range.Text
    Write-Host ("equation text: [" + $equationText + "]")
    Write-Host ("equation text code points: " + (Format-Codes $equationText))

    Write-Host '--- 5. equation -> LaTeX ---'
    $document.OMaths.Item(1).Range.Select()
    $message = $addinObject.ConvertSelectionToLatex()
    Write-Host ("message: " + $message)
    $documentText = $document.Content.Text
    Write-Host ("document text: [" + $documentText + "]")
    Write-Host ("document text code points: " + (Format-Codes $documentText))
    Test-It 'the document text is the LaTeX again' ($documentText.Contains($latex)) ("text=[" + $documentText + "]")
    Test-It 'no equation is left' ($document.OMaths.Count -eq 0) ("OMaths.Count=" + $document.OMaths.Count)

    Write-Host '--- 6. TeXToggle ---'
    Set-SelectedText $document $latex | Out-Null
    $message = $addinObject.TeXToggle()
    Write-Host ("message: " + $message)
    Test-It 'TeXToggle turned the LaTeX into an equation' ($document.OMaths.Count -eq 1) ("OMaths.Count=" + $document.OMaths.Count)
    $document.OMaths.Item(1).Range.Select()
    $message = $addinObject.TeXToggle()
    Write-Host ("message: " + $message)
    Test-It 'TeXToggle turned the equation back into LaTeX' ($document.OMaths.Count -eq 0 -and $document.Content.Text.Contains($latex)) ("text=[" + $document.Content.Text + "]")

    Write-Host '--- 7. ExportSelectionPng ---'
    Set-SelectedText $document $latex | Out-Null
    $message = $addinObject.ExportSelectionPng()
    Write-Host ("message: " + $message)
    $exported = if ($message -match 'image written to (.+)$') { $Matches[1] } else { $null }
    $written = $null -ne $exported -and (Test-Path -LiteralPath $exported)
    if ($written) {
        $bytes = [IO.File]::ReadAllBytes($exported)
        $written = $bytes.Length -gt 8 -and $bytes[0] -eq 0x89 -and $bytes[1] -eq 0x50 -and $bytes[2] -eq 0x4E -and $bytes[3] -eq 0x47
    }
    Test-It 'a PNG was written for the selection' $written ("path=" + $exported)
    Write-Host '--- 8. embedded equation object ---'
    $server = 'MathTypeRs.Equation.1'
    $registered = $null -ne (Get-ItemProperty "HKCU:\Software\Classes\$server\CLSID" -ErrorAction SilentlyContinue) -or
        $null -ne (Get-ItemProperty "HKLM:\Software\Classes\$server\CLSID" -ErrorAction SilentlyContinue)
    Set-SelectedText $document $latex | Out-Null
    # The body size the inline equation has to match: small four, 12 points. Set explicitly so
    # the check does not depend on the blank document's default font size.
    $word.Selection.Font.Size = 12
    $message = $addinObject.InsertInlineEquation()
    Write-Host ("message: " + $message)
    if ($registered) {
        $shapes = $document.InlineShapes.Count
        $progId = if ($shapes -ge 1) { $document.InlineShapes.Item(1).OLEFormat.ProgID } else { '' }
        Test-It 'an embedded equation object was inserted' ($shapes -eq 1 -and $progId -eq $server) ("InlineShapes=$shapes ProgID=$progId")
        $shape = $null
        $shapeHeight = -1
        $equationHeight = -1
        if ($shapes -eq 1) {
            $shape = $document.InlineShapes.Item(1)
            try {
                $reported = @($shape.OLEFormat.Object.GetSize())
                if ($reported.Count -ge 2) {
                    $equationHeight = [math]::Round([double]$reported[1], 1)
                }
            }
            catch { Write-Host ("  GetSize failed: " + $_.Exception.Message) }
            # Word gives the shape its new box when it handles the object's view change, which
            # arrives as a posted notification rather than inside the insert call. Until then the
            # shape keeps the default box, so its height is read until Word has caught up. The
            # deadline keeps a host that never applies the size a failure rather than a hang. The
            # height is read even when GetSize failed, so the detail shows what Word did set, and
            # a read that throws fails this check instead of ending the run.
            $deadline = (Get-Date).AddSeconds(5)
            while ($true) {
                try {
                    $shapeHeight = [math]::Round($shape.Height, 1)
                }
                catch {
                    Write-Host ("  reading the shape height failed: " + $_.Exception.Message)
                    $shapeHeight = -1
                    break
                }
                if ($equationHeight -le 0 -or [math]::Abs($shapeHeight - $equationHeight) -le 0.5) { break }
                if ((Get-Date) -ge $deadline) { break }
                Start-Sleep -Milliseconds 100
            }
        }
        # The object draws at the size it was set to, and Word's box around it has that same
        # height. A picture drawn at 12 pt inside an 18 pt box fails this check.
        Test-It 'the inline equation is set in the 12 pt body size' `
            ($equationHeight -gt 0 -and [math]::Abs($shapeHeight - $equationHeight) -le 0.5) `
            ("shape=$shapeHeight pt, GetSize=$equationHeight pt")
    }
    else {
        Write-Host ("  ($server is not registered yet, so an insert cannot be exercised)")
        Test-It 'a missing object server is reported clearly' `
            ($message.Contains($server) -and $message.Contains('install.ps1') -and $document.InlineShapes.Count -eq 0) `
            ("InlineShapes=" + $document.InlineShapes.Count)
    }
    Write-Host '--- 9. numbered equation ---'
    Set-SelectedText $document $latex | Out-Null
    $message = $addinObject.InsertNumberedRightEquation()
    Write-Host ("message: " + $message)
    $seqFields = @($document.Fields | Where-Object { $_.Code.Text -match 'SEQ MTEqn' })
    Test-It 'the numbered equation carries a SEQ MTEqn field' ($seqFields.Count -ge 1) ("fields=" + $document.Fields.Count)
    $document.Fields.Update() | Out-Null
    Test-It 'the number shows on the equation line' ($document.Content.Text -match '\(\d+\)') ("text=[" + $document.Content.Text + "]")
    $message = $addinObject.InsertChapterBreak()
    Write-Host ("message: " + $message)
    $chapFields = @($document.Fields | Where-Object { $_.Code.Text -match 'SEQ MTChap' })
    Test-It 'the chapter break carries a SEQ MTChap field' ($chapFields.Count -ge 1) ("fields=" + $document.Fields.Count)
    $message = $addinObject.InsertCrossReference()
    Write-Host ("message: " + $message)
    $refFields = @($document.Fields | Where-Object { $_.Code.Text -match 'REF ZEqnNum' })
    Test-It 'the cross-reference carries a REF field' ($refFields.Count -ge 1) ("fields=" + $document.Fields.Count)

    Write-Host '--- 10. copy and paste ---'
    # Step 9 set the whole document text, which replaced the object inserted in step 8 and left
    # the paragraph in a math run. A fresh document keeps the ASCII LaTeX ASCII instead of the
    # Unicode math italics Word stores under that run, and gives the copy check a real object.
    if ($registered -and $document.InlineShapes.Count -eq 0) {
        $document.Close(0)
        $document = $word.Documents.Add()
        Set-SelectedText $document $latex | Out-Null
        $word.Selection.Font.Size = 12
        $message = $addinObject.InsertInlineEquation()
        Write-Host ("message: " + $message)
    }
    if (-not $registered) {
        Write-Host '  (skipped: the object server is not registered, so no embedded equation exists to copy)'
    } elseif ($document.InlineShapes.Count -ge 1) {
        $document.InlineShapes.Item(1).Range.Select()
        $message = $addinObject.CopyEquation()
        Write-Host ("message: " + $message)
        $copied = $message.Contains('equation copied')
        $omathsBefore = $document.OMaths.Count
        if ($copied) {
            # Paste at the end of the document: the equation has to arrive as a native Word
            # equation, which is what the clipboard's Office Math branch is for (#79).
            $end = $document.Content
            $end.Collapse(0)
            $end.Select()
            $word.Selection.Paste()
            $pastedNative = $document.OMaths.Count -eq ($omathsBefore + 1)
        }
        Test-It 'the equation was copied to the clipboard' $copied ("message=" + $message)
        Test-It 'the copied equation pastes back as a native equation' `
            ($copied -and $pastedNative) `
            ("OMaths.Count=" + $document.OMaths.Count + " InlineShapes=" + $document.InlineShapes.Count)
    } else {
        Test-It 'an embedded equation is available to copy' $false ("InlineShapes=" + $document.InlineShapes.Count)
    }

    Write-Host '--- 11. save, close, reopen ---'
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $docx = Join-Path $env:TEMP "mathtype-word-verify-$stamp.docx"
    $saved = $false
    try {
        [string] $savePath = $docx
        [int] $saveFormat = 16
        $document.SaveAs2([ref] $savePath, [ref] $saveFormat)
        $document.Close(0)
        $document = $null
        $saved = Test-Path -LiteralPath $docx
        Test-It 'the document was saved' $saved $docx
    } catch {
        Test-It 'the document was saved' $false $_.Exception.Message
    }
    if ($saved) {
        # The first Word stays up for the no-selection checks below; the document it saved is
        # closed, so the second instance can open the file.
        $word2 = $null
        try {
            $word2 = New-Object -ComObject Word.Application
            $word2.DisplayAlerts = 0
            $doc2 = $word2.Documents.Open($docx, $false, $true)
            Test-It 'the saved document reopens' ($null -ne $doc2) $docx
            if ($registered) {
                Test-It 'the reopened document still holds the equation object' `
                    ($doc2.InlineShapes.Count -ge 1) ("InlineShapes=" + $doc2.InlineShapes.Count)
            }
            if ($pastedNative) {
                Test-It 'the reopened document still holds the pasted equation' `
                    ($doc2.OMaths.Count -ge 1) ("OMaths.Count=" + $doc2.OMaths.Count)
            }
            $doc2.Close(0)
            $word2.Quit()
            $word2 = $null
        } catch {
            Test-It 'the saved document reopens' $false $_.Exception.Message
            if ($null -ne $word2) { try { $word2.Quit() } catch { } }
        }
    }

    Write-Host '--- 12. insert without a selection ---'
    # The four insert commands have to work with only a caret, the way MathType's toolbar does.
    # The inline and display commands open an empty editor; the object server has to be given the
    # empty source, not its own default. The numbered commands write an empty Word equation.
    $emptyDoc = $null
    try {
        # The first Word is still running with the add-in loaded; a second host would have to
        # wait for its add-in manager, and a Word that is still shutting down answers an empty
        # COMAddIns collection. The document saved above is closed, so a new one is free.
        $emptyDoc = $word.Documents.Add()
        $pointer = Join-Path $env:TEMP 'mathtype-ole-server\current-handoff.txt'

        $message = $addinObject.InsertInlineEquation()
        Test-It 'an empty inline equation is inserted' `
            ($emptyDoc.InlineShapes.Count -eq 1 -and $message -like 'empty equation object*') `
            ("InlineShapes=" + $emptyDoc.InlineShapes.Count)
        if ($emptyDoc.InlineShapes.Count -eq 1) {
            $emptyInline = $emptyDoc.InlineShapes.Item(1).OLEFormat.Object
            Test-It 'the empty inline object holds no equation' ([string]::IsNullOrEmpty($emptyInline.GetLatex())) `
                ("latex=[" + $emptyInline.GetLatex() + "]")
            $handoffPath = if (Test-Path -LiteralPath $pointer) { (Get-Content -LiteralPath $pointer -Raw).Trim() } else { '' }
            $handoffText = if ($handoffPath -and (Test-Path -LiteralPath $handoffPath)) { Get-Content -LiteralPath $handoffPath -Raw } else { '<missing>' }
            Test-It 'the empty inline editor opens empty' ([string]::IsNullOrEmpty($handoffText)) ("handoff=[" + $handoffText + "]")
        }
        Get-Process mathtype-rs -ErrorAction SilentlyContinue | Stop-Process -Force
        $emptyDoc.Close(0)
        $emptyDoc = $null

        $emptyDoc = $word.Documents.Add()
        $message = $addinObject.InsertDisplayEquation()
        Test-It 'an empty display equation is inserted alone and centred' `
            ($emptyDoc.InlineShapes.Count -eq 1 -and $emptyDoc.Paragraphs.Item(1).Format.Alignment -eq 1) `
            ("InlineShapes=" + $emptyDoc.InlineShapes.Count)
        if ($emptyDoc.InlineShapes.Count -eq 1) {
            $emptyDisplay = $emptyDoc.InlineShapes.Item(1).OLEFormat.Object
            Test-It 'the empty display object holds no equation' ([string]::IsNullOrEmpty($emptyDisplay.GetLatex())) `
                ("latex=[" + $emptyDisplay.GetLatex() + "]")
        }
        Get-Process mathtype-rs -ErrorAction SilentlyContinue | Stop-Process -Force
        $emptyDoc.Close(0)
        $emptyDoc = $null

        $emptyDoc = $word.Documents.Add()
        $message = $addinObject.InsertNumberedRightEquation()
        Test-It 'an empty right-numbered equation is inserted' `
            ($emptyDoc.OMaths.Count -eq 1 -and $emptyDoc.Fields.Count -ge 1) `
            ("OMaths=" + $emptyDoc.OMaths.Count + " Fields=" + $emptyDoc.Fields.Count)
        $emptyDoc.Close(0)
        $emptyDoc = $null

        $emptyDoc = $word.Documents.Add()
        $message = $addinObject.InsertNumberedLeftEquation()
        Test-It 'an empty left-numbered equation is inserted' `
            ($emptyDoc.OMaths.Count -eq 1 -and $emptyDoc.Fields.Count -ge 1) `
            ("OMaths=" + $emptyDoc.OMaths.Count + " Fields=" + $emptyDoc.Fields.Count)
        $emptyDoc.Close(0)
        $emptyDoc = $null
    } catch {
        Test-It 'the no-selection insertion ran to completion' $false $_.Exception.Message
    } finally {
        Get-Process mathtype-rs -ErrorAction SilentlyContinue | Stop-Process -Force
        if ($null -ne $emptyDoc) { try { $emptyDoc.Close(0) } catch { } }
    }
}
catch {
    Write-Host ("the run stopped early: " + $_.Exception.Message)
    Test-It 'the test ran to completion' $false $_.Exception.Message
}
finally {
    Write-Host '--- 13. clean up ---'
    # Every equation object opens its editor when it is inserted; the ones this run started
    # must not be left open behind the script.
    Get-Process mathtype-rs, mathtype-ole-server -ErrorAction SilentlyContinue | Stop-Process -Force
    if ($null -ne $document) {
        try { $document.Close(0) } catch { Write-Host ("closing the document failed: " + $_.Exception.Message) }
    }
    if ($null -ne $word) {
        try { $word.Quit() } catch { Write-Host ("quitting Word failed: " + $_.Exception.Message) }
        [Runtime.InteropServices.Marshal]::ReleaseComObject($word) | Out-Null
    }
    if ($null -ne $exported -and (Test-Path -LiteralPath $exported)) { Remove-Item -LiteralPath $exported -Force }
    if ($null -ne $docx -and (Test-Path -LiteralPath $docx)) { Remove-Item -LiteralPath $docx -Force }
    if ($Installed) {
        Test-It 'the installed add-in is still registered' (Test-Path -LiteralPath $addinKey) $addinKey
    } else {
        & (Join-Path $here 'uninstall.ps1') | Out-Host
        Test-It 'the add-in is unregistered' (-not (Test-Path -LiteralPath $addinKey)) $addinKey
    }
}

$failed = @($checks | Where-Object { -not $_.Ok })
Write-Host ''
Write-Host ("checks passed: {0} of {1}" -f ($checks.Count - $failed.Count), $checks.Count)
if ($failed.Count -eq 0) {
    Write-Host 'PASS'
    exit 0
}
Write-Host 'FAIL'
foreach ($check in $failed) {
    Write-Host ("  failed: " + $check.Name + " -- " + $check.Detail)
}
exit 1
