# 0520: The region file says which trees stand where

Status: accepted
Date: 2026-12-30

## Context

A tree in a tile has a species (open-world ADR 0720). The source of the map gives few trees and
seldom says what they are. The City of Santa Monica publishes what is planted on each street, but
its list could not be read here: the site does not allow automatic reading.

## Decision

- The region file has four lines: `trees-on NAME` for one street by name, and `street-trees`,
  `median-trees` and `garden-trees` for a box of degrees or the whole region. The first that holds
  is taken. Each gives species and how often each is met.
- A street has one species along it for about 1.2 km, as streets here do. A garden draws for
  each tree.
- Streets by name are from the city's Urban Forest Master Plan of 2017 and a guide to flowering
  trees by PBS SoCal: Ocean Avenue, Wilshire Boulevard, Montana Avenue, San Vicente Boulevard, La
  Mesa Drive and others. How much there is of each species elsewhere is near a count that the US
  Forest Service published. Which other street has which species is our own draw, not a survey.
- What the source says of a tree wins, and crowns are cut back beside walls.

## Consequences

- Built tiles have to be made again, `--only built`, with the core that reads version 17.
- With the city's list, more `trees-on` lines would make each street right, with no new code.
- A region without such lines has the three plain kinds, as before.
