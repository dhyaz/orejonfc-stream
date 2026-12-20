Option Explicit

Dim fso, sh, root, exe, baseUrl, i, ok
Set fso = CreateObject("Scripting.FileSystemObject")
Set sh = CreateObject("WScript.Shell")

root = fso.GetParentFolderName(WScript.ScriptFullName)
exe = root & "\backend-rs\target\release\orejona-backend.exe"
baseUrl = "http://127.0.0.1:8124"

Function ServerReady()
    On Error Resume Next
    Dim req
    Set req = CreateObject("WinHttp.WinHttpRequest.5.1")
    req.SetTimeouts 400, 400, 400, 400
    req.Open "GET", baseUrl & "/api/health", False
    req.Send
    ServerReady = (Err.Number = 0 And req.Status = 200)
    Err.Clear
End Function

If Not fso.FileExists(exe) Then
    MsgBox "No se encontro el ejecutable del backend:" & vbCrLf & exe, 16, "Orejona FC"
    WScript.Quit 1
End If

If Not ServerReady() Then
    sh.CurrentDirectory = root
    sh.Run """" & exe & """", 0, False
    For i = 1 To 30
        WScript.Sleep 400
        If ServerReady() Then Exit For
    Next
End If

If ServerReady() Then
    sh.Run baseUrl & "/panel.html", 1, False
Else
    MsgBox "No se pudo iniciar el servidor en " & baseUrl & "." & vbCrLf & "Revisa que el puerto 8124 este libre.", 16, "Orejona FC"
    WScript.Quit 1
End If
