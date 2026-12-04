# 0035: Finding Bandcamp and SoundCloud pages

Date: 4 December 2026. Status: accepted. Adds to [ADR 0024](0024-guessing-bandcamp-pages.md).

## Context

Edits, bootlegs and label exclusives are often only on Bandcamp or SoundCloud. Reading a pasted page works well, but finding it meant opening a browser, searching, copying the address and pasting it into Prep. Guessed addresses (ADR 0024) find a track only when the seller's name is on the file. Bandcamp's `robots.txt` disallows `/search` and `/api/`, so the app cannot search Bandcamp itself.

## Decision

- **Store search for the user.** Prep has Find on Bandcamp and Find on SoundCloud. The core builds the store's own search address from the track's artist and full title. The desktop app opens it in a separate window that has no capabilities, so nothing on the page can call the app. The window's address is watched, and when it shows a track, album or set page, Prep offers Use this page, which looks it up as a pasted link. In a browser the search opens in a new tab and the user pastes the address.
- **Paste or drop anywhere in Prep.** A link pasted outside a text box, or dropped on Prep, is looked up for the open track. The core decides whether it is a release, as it does for the link box.
- **MusicBrainz links.** A release lookup asks for its URL relationships. When a track is still unsettled and a MusicBrainz release was found for it, the Bandcamp and SoundCloud pages that release links to are read, at most 3, and a Bandcamp seller joins the sellers its addresses are guessed under.
- **Optional search key.** With a Tavily key in Settings, a track that every free step missed is searched on the web, limited to `bandcamp.com` and `soundcloud.com`. Up to 3 store pages from the results are read with the store's own provider. Tavily's text is never used as a tag. The key is kept in the OS credential store (ADR 0016) and answers are cached in `provider_cache` for 30 days like any other.

## Why

The user's own browsing and a search API are both allowed where an automated search of the store is not. Reading the store page itself, with the provider that already reads pasted pages, keeps one parser per store and one confidence rule. Running the paid-tier search last means a free account's 1,000 monthly searches go only to tracks nothing else found.

## What else was considered

- Odesli (`api.song.link`) maps a track between streaming services without a key, at about 10 requests a minute. Its platforms include SoundCloud but not Bandcamp, and it starts from a link the track already has, so a track it could help with is usually already matched. Not used.
- Serper and a SearXNG address as other search keys. One search API is enough to prove the step; another can be added behind the same provider seam if Tavily changes its free tier.

## What follows from it

- An unsettled track with a MusicBrainz release costs one more MusicBrainz request, at 1 a second.
- The desktop store window shows third-party pages. It never gets IPC access, and it cannot open new windows.
- In the desktop app the webview handles file drops, so a link dragged from a browser may not reach the page. Pasting works in both.
