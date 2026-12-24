# Windows installation and code signing policy

[日本語](#日本語)

The Windows x86-64 wheel contains `ezjww/_core.pyd`, a native library loaded
by `import ezjww`. Windows 11 Smart App Control can block the library even when
pip has installed the package successfully. The PyPI wheel for **0.8.1** has
no embedded Authenticode signature.

## Check an installation

Run these commands in PowerShell with the affected Python environment active.
They locate the extension from package metadata without importing it.

```powershell
python -m pip show ezjww
$pyd = python -c "from importlib.metadata import distribution; print(distribution('ezjww').locate_file('ezjww/_core.pyd'))"
Get-AuthenticodeSignature -LiteralPath $pyd | Format-List Status, SignatureType, SignerCertificate, TimeStamperCertificate
Get-FileHash -LiteralPath $pyd -Algorithm SHA256
```

`NotSigned` alone does not establish why an import failed. For an application
control error, check Windows Security under **App & browser control** and match
the time and path in Event Viewer under **Applications and Services Logs →
Microsoft → Windows → CodeIntegrity → Operational**. Event **3077** identifies
the file and policy that blocked it. A related **3089** event provides signature
details. A dependency may be the blocked file.

Keep protection enabled. When [reporting a problem](https://github.com/monozukuri-ai/ezjww/issues),
include the Windows build, Python and ezjww versions, exact error, blocked
filename, policy, signature status and SHA-256. Redact personal paths and
company identifiers. No drawing is needed to diagnose an import failure.
To remove the package, run `python -m pip uninstall ezjww`.

See Microsoft's [Smart App Control FAQ](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions)
and [App Control events](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations).

## Code signing policy

**Proposed policy pending enrollment.** Check the signature on the installed
file to determine whether a particular wheel was signed. The planned provider
credit for signed releases is “Free code signing provided by
[SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).”

- The proposed committer, reviewer and signing approver is the project
  maintainer [@neka-nat](https://github.com/neka-nat). External contributions
  require maintainer review. Each signing request requires manual approval.
- The scope is the Windows `_core.pyd` built from this repository by
  [GitHub Actions](../.github/workflows/release.yml). The signing service
  receives the native library and build information. Local source builds and
  other distributions are outside this policy.
- The Python package processes drawings locally. It sends no telemetry and
  uploads no drawings. The signing process does not use customer drawings.

Maintainers can follow the [release instructions](RELEASING.md#windows-signing).

## 日本語

Windows 版の `import ezjww` では、Rust 製の拡張モジュール `_core.pyd`
を読み込みます。インストールが成功しても、Windows 11 のスマート アプリ
コントロールが読み込みを止めることがあります。PyPI の 0.8.1 は未署名です。

1. 問題が起きた Python 環境で[上の PowerShell コマンド](#check-an-installation)を実行します。
   `ezjww` を読み込まずにバージョン、署名、SHA-256 を確認できます。
2. 「Windows セキュリティ」の「アプリとブラウザー コントロール」で保護の状態を確認します。
   保護は有効なままにしてください。
3. イベント ビューアーの「アプリケーションとサービス ログ → Microsoft → Windows →
   CodeIntegrity → Operational」で、エラー発生時刻のイベント ID **3077** を確認します。
   ブロック対象のファイル名とポリシー名を確認してください。関連する **3089** に署名情報があります。
4. [不具合報告](https://github.com/monozukuri-ai/ezjww/issues)には、Windows・Python・ezjww のバージョン、
   エラー文、対象ファイル名、ポリシー名、署名状態、SHA-256 を記載してください。
   ユーザー名や社内パスは伏せてください。図面の添付は不要です。

[Microsoft のよくある質問](https://support.microsoft.com/ja-jp/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions)
も参照してください。
