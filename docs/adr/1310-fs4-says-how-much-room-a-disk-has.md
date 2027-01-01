# 1310: `fs4` says how much room a disk has

Date: 2027-01-01. Status: accepted. Builds on open-world 1517.

## Decision

- **On the desktop `earth-platform-native` asks `fs4`** (MIT or Apache-2.0) for the bytes that are
  left and that there are where the saves lie. The standard library has no call for it, and our own
  would be unsafe code for three systems. It is used for this one question, without its locks or
  its async half.
- A write that finds the disk full is `StorageError::Full`, and the part that was written is taken
  away. The save that was there before is written over only once the new one is whole.
- **In a page** browsers give a site about five million characters and do not say how many are left,
  so what the site keeps is counted and the rest is taken to be there. Two characters hold a byte.
  What the browser refuses is `Full` too, as it has no other reason.

## Consequences

- A browser that gives a site less than others tells late, when it refuses.
- On a desktop where the folder is not there yet, the nearest folder above it is asked.
