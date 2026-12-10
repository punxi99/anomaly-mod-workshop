import re
import sys
import time
from html.parser import HTMLParser
from pathlib import Path

import requests

GITHUB = "https://codeload.github.com/lTheon/iTheon-PDA-Taskboard/zip/0144d3066a86db3af07f943edc06d7dba658359a"
MODDB = "https://www.moddb.com"

class MirrorList(HTMLParser):
    def __init__(self, mod_id):
        super().__init__()
        self.pattern = re.compile(r"/downloads/mirror/" + str(mod_id) + r"/[0-9]+/[0-9a-fA-F]+/?")
        self.paths = []

    def handle_starttag(self, tag, attrs):
        href = dict(attrs).get("href") or ""
        if tag == "a" and self.pattern.fullmatch(href) and href not in self.paths:
            self.paths.append(href)

def fetch(session, mod_id, output, size):
    headers = {}
    if mod_id:
        start = MODDB + "/addons/start/" + str(mod_id)
        with session.get(start, timeout=(15, 30)) as page:
            page.raise_for_status()
            mirrors = MirrorList(mod_id)
            mirrors.feed(page.text)
        if not mirrors.paths:
            raise ValueError("MIRROR")
        url = MODDB + mirrors.paths[0]
        headers["Referer"] = start
    else:
        url = GITHUB
    with session.get(url, headers=headers, stream=True, timeout=(15, 45)) as response:
        response.raise_for_status()
        if "text/html" in response.headers.get("Content-Type","").lower():
            raise ValueError("MIRROR")
        count = 0
        last_report = time.monotonic()
        with output.open("wb") as stream:
            for chunk in response.iter_content(256 * 1024):
                count += len(chunk)
                if count > size:
                    raise ValueError("SIZE")
                stream.write(chunk)
                if time.monotonic() - last_report >= 3:
                    print("BYTES", count, flush=True)
                    last_report = time.monotonic()
        if count != size:
            raise ValueError("SIZE")

def main():
    mod_id, output, size = int(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
    with requests.Session() as session:
        for attempt in range(3):
            try:
                fetch(session, mod_id, output, size)
                return 0
            except requests.HTTPError as error:
                status = error.response.status_code
                if status < 500 or attempt == 2:
                    print("HTTP",status)
                    return 1
            except (requests.Timeout, requests.ConnectionError, requests.exceptions.ChunkedEncodingError):
                if attempt == 2:
                    print("NETWORK")
                    return 1
            except ValueError as error:
                print(str(error))
                return 1
            except OSError:
                print("IO")
                return 1
            time.sleep(attempt+1)
    return 1

if __name__ == "__main__":
    sys.exit(main())
