# FluentRead Desktop - Privacy Policy

**Last updated: 2026-11-25**

## Overview

FluentRead Desktop is a local-first translation application designed with privacy in mind. This policy explains what data we collect, how we use it, and your rights.

## Data We Collect

### Local Data (Stored on Your Device Only)
- **Translation History**: Source text, translated text, languages, timestamps, and service used
- **Vocabulary/Word Book**: Words you save with definitions and notes
- **Settings**: Preferred languages, translation service, hotkeys, theme, OCR engine
- **Application Cache**: Temporary files for performance

### Network Data (Only When You Use Translation)
When you translate text, the text is sent to the selected translation provider:
- **Google Translate**: Text sent to translate.googleapis.com
- **DeepLX**: Text sent to configured DeepLX endpoint
- **MyMemory**: Text sent to api.mymemory.translated.net
- **DeepL**: Text sent to api.deepl.com (requires your API key)
- **Microsoft Translator**: Text sent to Microsoft endpoints (requires your API key)

**We do not operate any translation servers.** All translations go directly from your device to the provider.

## Data We Do NOT Collect
- Personal identification information
- Browsing history or application usage outside FluentRead
- Keystrokes or clipboard content (except when you explicitly translate)
- Analytics, telemetry, or crash reports
- Any data for advertising or profiling

## Data Storage
- All local data stored in SQLite database in your application data directory
- No cloud sync in current version (planned for future with explicit opt-in)
- You can delete all data via Settings → Reset or by removing `~/.local/share/fluentread-desktop/`

## Third-Party Services
Each translation provider has its own privacy policy:
- [Google Privacy Policy](https://policies.google.com/privacy)
- [DeepL Privacy Policy](https://www.deepl.com/privacy)
- [MyMemory Privacy Policy](https://mymemory.translated.net/doc/privacy.php)
- [Microsoft Privacy Statement](https://privacy.microsoft.com/)

## Your Rights
- **Access**: View all stored data in Settings
- **Deletion**: Clear history/vocabulary or uninstall app
- **Portability**: Export data as JSON from Settings
- **Control**: Choose which translation provider to use

## Changes to This Policy
We will notify you of any material changes via the application update mechanism or GitHub releases.

## Contact
For privacy questions: privacy@fluentread.app