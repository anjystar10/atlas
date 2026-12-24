// "Prove it's you" with Windows Hello (face, fingerprint or the PC's PIN), for Erase Atlas.
//
// What Electron can do: nothing here. systemPreferences.promptTouchID is macOS only, and a page can only ask Windows
// Hello through WebAuthn from a real web address, not from Atlas's own files. Windows' own call for this is
// UserConsentVerifier. A native module could make it; instead Windows PowerShell 5.1, which every Windows 10 and 11
// has and Atlas already uses for the mouse and keyboard, makes the same call, so nothing is added to the installer.
// The prompt is Windows' own secure window over Atlas's (RequestVerificationForWindowAsync): no page, bot or program
// of the user's can press anything in it, and the face, finger or PIN never reaches Atlas. Atlas gets one word back.
//
// It fails closed: only the exact word "Verified", from the program started here, counts. No Hello set up, an answer
// that can't be read, a timeout, another system: not proven, so nothing is erased.
'use strict';
const { spawn } = require('child_process');
const crypto = require('crypto');
const path = require('path');

const WAIT_MS = 120_000;
/** IAsyncOperation<UserConsentVerificationResult>; test/erase.test.mjs works it out from the type's name. */
const RESULT_IID = 'fd596ffd-2318-558f-9dbe-d21df43764a5';

const script = (body) => `$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
try {
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Security.Credentials.UI.UserConsentVerifier, Windows.Security.Credentials.UI, ContentType = WindowsRuntime]
$asTask = @([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation\`1' })[0]
function Wait-Op($op, $type) { $t = $asTask.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(); $t.Result }
${body}
} catch { $r = 'Error' }
[Console]::Out.Write("$env:ATLAS_HELLO_ID $r")`;

const CHECK = script(`$r = Wait-Op ([Windows.Security.Credentials.UI.UserConsentVerifier]::CheckAvailabilityAsync()) ([Windows.Security.Credentials.UI.UserConsentVerifierAvailability])`);

const INTEROP = `Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices; using System.Runtime.InteropServices.WindowsRuntime;
[ComImport, Guid("39E050C3-4E74-441A-8DC0-B81104DF949C"), InterfaceType(ComInterfaceType.InterfaceIsIInspectable)]
public interface IAtlasHello { [return: MarshalAs(UnmanagedType.IInspectable)] object RequestVerificationForWindowAsync(IntPtr window, [MarshalAs(UnmanagedType.HString)] string message, [In] ref Guid riid); }
public static class AtlasHello {
  public static IAtlasHello Factory(Type t) { return (IAtlasHello)WindowsRuntimeMarshal.GetActivationFactory(t); }
  public static object Ask(Type t, long window, string message) { Guid g = new Guid("${RESULT_IID}"); return Factory(t).RequestVerificationForWindowAsync(new IntPtr(window), message, ref g); }
}
"@ -ReferencedAssemblies System.Runtime.WindowsRuntime, System.Runtime, System.Runtime.InteropServices.WindowsRuntime
$verifier = [Windows.Security.Credentials.UI.UserConsentVerifier]`;

const ASK = script(`${INTEROP}
$message = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($env:ATLAS_HELLO_TEXT))
$r = Wait-Op ([AtlasHello]::Ask($verifier, [long]$env:ATLAS_HELLO_WINDOW, $message)) ([Windows.Security.Credentials.UI.UserConsentVerificationResult])`);

/** Everything ask() needs, without asking: that the call exists here and can be reached (for the tests; shows nothing). */
const REACH = script(`${INTEROP}
$r = if ([AtlasHello]::Factory($verifier)) { 'Reachable' } else { 'Error' }`);

/** The one word of the answer that carries [id], this question's own number; anything else is no answer. */
function answer(out, id) { const m = /^([0-9a-f]{24}) (\w+)$/.exec(String(out).trim()); return m && m[1] === id ? m[2] : 'Error'; }

/** Runs [text] in Windows' own PowerShell (by its full path, so no other program of that name) and returns its one word. */
function run(text, env, ms) {
  return new Promise((resolve) => {
    if (process.platform !== 'win32') return resolve('NotWindows');
    const id = crypto.randomBytes(12).toString('hex');
    const exe = path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe');
    let p, out = '';
    try {
      p = spawn(exe, ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', Buffer.from(text, 'utf16le').toString('base64')],
        { windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'], env: { ...process.env, ...env, ATLAS_HELLO_ID: id } });
    } catch { return resolve('Error'); }
    const t = setTimeout(() => { try { p.kill(); } catch {} resolve('TimedOut'); }, ms);
    p.stdout.on('data', (d) => { if (out.length < 4000) out += d; });
    p.on('error', () => { clearTimeout(t); resolve('Error'); });
    p.on('close', () => { clearTimeout(t); resolve(answer(out, id)); });
  });
}

/** Can Windows ask who's there? 'Available', or why not (DeviceNotPresent, NotConfiguredForUser, DisabledByPolicy, …). Shows nothing. */
const available = () => run(CHECK, {}, 20_000);
const reachable = () => run(REACH, {}, 30_000);
/** Shows Windows' own prompt over [win] and returns its answer; only 'Verified' is a yes. */
function ask(win, message) {
  const h = win.getNativeWindowHandle(), id = h.length >= 8 ? h.readBigInt64LE(0) : BigInt(h.readInt32LE(0));
  return run(ASK, { ATLAS_HELLO_WINDOW: String(id), ATLAS_HELLO_TEXT: Buffer.from(String(message), 'utf8').toString('base64') }, WAIT_MS);
}
/** What to tell him when it isn't a yes. */
function why(word) {
  if (word === 'NotConfiguredForUser' || word === 'DeviceNotPresent') return "Windows Hello isn't set up on this PC, so Atlas can't check that it's you, and it erases nothing. Set up a PIN in Windows Settings → Accounts → Sign-in options, then try again.";
  if (word === 'DisabledByPolicy') return "Windows Hello is turned off on this PC, so Atlas can't check that it's you, and it erases nothing.";
  if (word === 'Canceled' || word === 'TimedOut') return "You didn't confirm it's you, so nothing was erased.";
  if (word === 'RetriesExhausted') return 'Windows Hello turned it down too many times, so nothing was erased. Try again later.';
  return "Windows couldn't check that it's you just now, so nothing was erased.";
}

module.exports = { available, reachable, ask, why, answer, RESULT_IID };
