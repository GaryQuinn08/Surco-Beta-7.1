$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Surco Beta · Vincular Spotify Premium'
$form.ClientSize = New-Object System.Drawing.Size(460,150)
$form.StartPosition = 'CenterScreen'
$label = New-Object System.Windows.Forms.Label
$label.Text = 'Pega tu clave personal de Soloist. Se guardará solo en esta PC.'
$label.Location = New-Object System.Drawing.Point(16,16)
$label.Size = New-Object System.Drawing.Size(425,32)
$entry = New-Object System.Windows.Forms.TextBox
$entry.UseSystemPasswordChar = $true
$entry.Location = New-Object System.Drawing.Point(16,55)
$entry.Size = New-Object System.Drawing.Size(425,24)
$ok = New-Object System.Windows.Forms.Button
$ok.Text = 'Guardar'
$ok.Location = New-Object System.Drawing.Point(250,100)
$ok.DialogResult = [System.Windows.Forms.DialogResult]::OK
$cancel = New-Object System.Windows.Forms.Button
$cancel.Text = 'Cancelar'
$cancel.Location = New-Object System.Drawing.Point(350,100)
$cancel.DialogResult = [System.Windows.Forms.DialogResult]::Cancel
$form.Controls.AddRange(@($label,$entry,$ok,$cancel))
$form.AcceptButton = $ok
$form.CancelButton = $cancel
if ($form.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK -and $entry.Text.Trim().Length -gt 0) {
    [Console]::WriteLine($entry.Text.Trim())
    $entry.Clear()
    $form.Dispose()
    exit 0
}
$form.Dispose()
exit 1
