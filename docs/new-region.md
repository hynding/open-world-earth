# Starting a new region

A region is a place built at full detail: its ground, streets, buildings and trees. It
is one text file. Nothing in the program names it.

```sh
cargo run --release -p earth-pipeline -- new-region
```

asks what it is called, where its middle is and how large it is. It looks up which
sources cover the place and writes `regions/NAME.region`. Then it tells the two commands
that build it and play in it:

```sh
cargo run --release -p earth-pipeline -- build --region regions/NAME.region --out data/NAME
cargo run --release -p earth-client -- --tiles data/NAME --play LATITUDE,LONGITUDE
```

`--title`, `--name`, `--at LAT,LON`, `--size KM` or `KM,KM` and `--out FILE` answer a
question beforehand. With the first four it asks nothing.

## What covers a place

| What | From | Where |
| --- | --- | --- |
| Ground heights | USGS 3D Elevation Program, 10 m | The United States |
| | Copernicus elevation model, 30 m | The rest of the world. It is of the surface, so the ground is rougher, and woods and large buildings are low hills in it |
| Sea floor | USGS coastal models, 1 m and coarser | Some coasts of the United States. Elsewhere it is modelled from the distance to the shore |
| Ground colour | Sentinel-2, 10 m, the clearest pictures of 2024 | Everywhere up to 80 degrees north and south |
| Buildings, streets, names | Overture Maps, release of 18 December 2024 | Everywhere, as far as people have mapped it |

All may be used freely with the credits that the build writes beside the tiles and the
game shows.

## Making it that place

A new region builds as it is, with plain houses and the usual trees. These lines make it
look like where it is. `regions/santa-monica-palisades.region` has all of them, with
comments.

| Line | What it says |
| --- | --- |
| `bounds WEST SOUTH EAST NORTH` | The area, in degrees |
| `elevation KIND TILE...` | Ground heights: `usgs-3dep-13` or `copernicus-30m`, and the one-degree tiles. `n35w119@2024-02-07` is a tile as it was published on that day; without a day it is the newest, which changes |
| `sea-floor usgs-coned MODEL DATE PIXEL_M PREFIX TILE...` | The measured sea floor: a model that NOAA has on AWS, the day of its last survey, how fine a copy is read, and its files |
| `geology nps-gri DATASET FILE DATE` | The map of what rock and soil lies below the surface: a geologic map of the National Park Service for a park, its name on data.gov, the archive in it with the map for globes, and its day. Without one the ground is earth all the way down |
| `imagery sentinel-2-l2a PATH DATE` | A picture of the ground. One for each that is needed |
| `snapshot-before DATE` | Pictures, the map, and heights and sea floors with a day have to be from before that day |
| `house-styles [WEST SOUTH EAST NORTH] STYLE SHARE ...` | How often houses are in each style, there or everywhere. The first line that holds counts |
| `block-styles ...` | The same for larger buildings |
| `trees-on STREET: SPECIES SHARE ...` | What stands along a street |
| `street-trees`, `median-trees`, `garden-trees` | The same for the other streets, between the halves of wide ones, and for gardens and parks |
| `no-track WORDS`, `trains-on WORDS: passengers` | Which railways are not there, and what runs on the others: `passengers`, `freight` or `none` |
| `public-name WORDS` | Buildings with these words in their name are shown with it |
| `fire-station NUMBER LATITUDE LONGITUDE` | A station whose building gets doors for its engines |
| `pier-steps`, `cave`, `crag`, `sea-arch`, `sea-cave`, `tide-pools`, `rocks-by-trails` | What no map has the shape of |

If a cloud lies on the ground, take the next picture: the file has it in a comment.

## What stays as it is

The missions, bus lines, landmarks with a model of their own and the climate are those of
Santa Monica, and only there. Traffic keeps to the right everywhere. What you add yourself
goes into a mod: see [modding.md](modding.md).
