param([string]$Destination = (Join-Path $PSScriptRoot '..\target\release\models\paddleocr-v5'))
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
$models = @(
    @{ Name='det.onnx'; Repo='PP-OCRv5_mobile_det_onnx'; Revision='e6f4fa85f00e168c862bc462aebca69eef9b3d3d'; Sha='a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d' },
    @{ Name='rec_multi.onnx'; Repo='PP-OCRv5_mobile_rec_onnx'; Revision='ed152b8b495f84de93cda5709d768548a9127622'; Sha='da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092' },
    @{ Name='rec_thai.onnx'; Repo='th_PP-OCRv5_mobile_rec_onnx'; Revision='1d4adbbafb1034a2fd6618498575b81ea7b69f69'; Sha='27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f' }
)
foreach ($model in $models) {
    $file = Join-Path $Destination $model.Name
    if ((Test-Path -LiteralPath $file) -and ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $model.Sha)) { continue }
    $temp = "$file.download"
    try {
        $url = "https://huggingface.co/PaddlePaddle/$($model.Repo)/resolve/$($model.Revision)/inference.onnx"
        Invoke-WebRequest -Uri $url -OutFile $temp
        if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $model.Sha) { throw "Checksum mismatch for $($model.Name)" }
        Move-Item -LiteralPath $temp -Destination $file -Force
    } finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp } }
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\crates\ocr\models\keys_multi.txt') -Destination $Destination -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\crates\ocr\models\keys_thai.txt') -Destination $Destination -Force
Write-Host "PaddleOCR models installed in $Destination"
