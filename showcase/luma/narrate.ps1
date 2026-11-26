param([Parameter(Mandatory=$true)][string]$Manifest)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$demoManifest = Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json
$demoVoice = New-Object System.Speech.Synthesis.SpeechSynthesizer
$demoVoice.SelectVoice('Microsoft Hanhan Desktop')
$demoVoice.Rate = 0
$demoVoice.Volume = 100
try {
    foreach ($demoClip in $demoManifest) {
        $demoVoice.SetOutputToWaveFile($demoClip.path)
        $demoVoice.Speak([string]$demoClip.text)
        $demoVoice.SetOutputToNull()
    }
} finally {
    $demoVoice.Dispose()
}
Write-Output "Synthesized $($demoManifest.Count) Chinese narration clips."
