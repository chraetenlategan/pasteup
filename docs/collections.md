# Collections

A collection is a list of links in one JSON file, hosted anywhere public. GitHub Pages is a good place for it: fork this repository or make your own, add the file, turn Pages on, and paste the file's address into Pasteup. Pasteup keeps following it, so whatever you add later turns up on your desktop.

```json
{
  "name": "Mountain passes",
  "mode": "nature",
  "items": [
    { "url": "https://example.com/stelvio.jpg", "title": "Stelvio", "credit": "Anna, CC BY 4.0" },
    { "url": "https://youtu.be/aqz-KE-bpKQ" },
    { "url": "pictures/furka.jpg", "mode": "cars" }
  ]
}
```

| Field | Meaning |
| --- | --- |
| `name` | Shown in the list of things you follow. |
| `mode` | Which mode the items are filed under. An item can override it. |
| `url` | A picture, video or YouTube link. A relative address is read from where the file lives, so pictures can sit in the same repository. |
| `title`, `credit` | Optional. Shown under the preview. Please credit photographers. |

For safety a collection can only point at public web addresses, never at files on the reader's computer or devices on their network.

The four starter collections in `site/public/collections` link to openly licensed photos on Wikimedia Commons.
