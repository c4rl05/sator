# Sator architecture

This is the design. What is not built yet is marked as *planned*, and [First version](#first-version) lists what is.

## What Sator is

A general-purpose, deterministic procedural content generation library written in Rust, for native and WebAssembly.

It takes a description of how to build something and returns geometry with attributes. It does not draw, play sound, read files or know what the geometry is for.

It combines three ideas:

| From | What Sator takes | Question it answers |
|---|---|---|
| Houdini | The data model | What is geometry? |
| Blender Geometry Nodes | Fields | How are values described? |
| Unreal Engine PCG | Partitioned worlds | How is something too large to build at once generated? |

## Principles

1. **The data model is Houdini's.** When there is a question about how it should behave, the answer is what Houdini does.
2. **Same input, same result.** On every platform, in any order, with any number of threads.
3. **It starts small.** The data model is complete from the start. Operations are added when asked for, together with their immediate family.
4. **It has no opinion about its use.** Nothing in the library refers to a particular application, renderer or engine.
5. **It is easy for AI agents to use.** An agent should be able to write a description, run it and correct its own mistakes from what Sator returns, without a person looking at the result. What helps an agent helps people too.

## Overview

```
 DESCRIPTION                       SATOR                        RESULT
┌──────────────────┐     ┌──────────────────────────┐     ┌──────────────────┐
│ operations       │     │ OPERATIONS               │     │ GEOMETRY         │
│ and their fields │ ──► │ geometry in, geometry out│ ──► │ points, vertices,│
│ seed             │     ├──────────────────────────┤     │ primitives,      │
│ input geometry   │     │ FIELDS                   │     │ detail, and      │
└──────────────────┘     │ values for each element  │     │ their attributes │
                         ├──────────────────────────┤     └──────────────────┘
                         │ DATA MODEL               │
                         └──────────────────────────┘
```

## Data model

The same as Houdini's. A piece of geometry has four levels, and attributes can live on any of them.

| Level | What it is |
|---|---|
| **Point** | A position in space. It can be shared by several primitives, or belong to none |
| **Vertex** | A corner of one primitive. It refers to a point |
| **Primitive** | A shape made of vertices, such as a polygon or a curve |
| **Detail** | The whole geometry. There is exactly one |

Two triangles that share an edge have 4 points, 6 vertices, 2 primitives and 1 detail:

```
 point 0 ───── point 1        primitive 0   vertices 0 1 2   →  points 0 1 2
    │        ╱    │           primitive 1   vertices 3 4 5   →  points 2 1 3
    │  0   ╱   1  │
    │    ╱        │
 point 2 ───── point 3
```

Points without primitives are valid geometry. Scattered points and grids of points are the common case.

### Attributes

An attribute is a named value stored for every element of one level. It has:

- a **name**, such as `P` or `Cd`
- a **level**: point, vertex, primitive or detail
- a **type**: integer, float or string, with a size, such as 3 floats, or an array of them
- a **meaning**, such as position, vector, normal, color or quaternion, which decides how a transform affects it
- a **default**, used for new elements

Rules, as in Houdini:

- Every point has a position, `P`.
- The same name can exist on more than one level. When one value is needed, the most specific level wins: vertex, then point, then primitive, then detail.
- Moving an attribute from one level to another is an explicit operation, called promotion. *Planned.*
- Standard names keep their Houdini meaning, including `P`, `N`, `Cd`, `Alpha`, `uv`, `pscale`, `scale`, `orient`, `up`, `v`, `id` and `name`.

### Groups

A group is a named set of points, vertices, primitives or edges. Operations keep groups up to date. *Planned:* limiting an operation to a group, and reading groups in fields.

### Numbers and identity

Elements are numbered from 0 with no gaps, so removing one renumbers those after it. When an element has to be recognized later, it carries an `id` attribute. Randomness follows `id` when there is one, so removing an element does not change the others.

## Operations

An operation takes geometry and returns new geometry. Its inputs never change. Data that an operation leaves alone is shared with the result, not copied.

Operations can be chained, by giving the result of one to the next.

*Planned:* a chain described as data. That allows it to be saved, sent, edited and run without compiling Rust. The saved format is JSON, fields included. Sator converts a chain to and from JSON text, and the application handles the files. Geometry is not saved as JSON: results stay as plain arrays.

## Fields

A field is a description of a value, computed later for each element. It can read:

- attributes of the element
- its number and position
- a seed, for randomness
- noise and ordinary math

A field has no value by itself. It gets one when an operation evaluates it on some geometry, so the same field works on any geometry that has what it reads.

Most operation settings accept a field in place of a fixed value. For example:

```
 grid of points
   → delete points       where distance from the Z axis < 3
   → set pscale          to noise(P) × 0.5
   → set orient          to a turn that grows with P.z
```

This keeps the number of operations low. A tunnel, a checker pattern and a twist need no operations of their own: they are fields.

A field reads attributes from the level it is evaluated on. Reading from another level requires promotion first, as in Houdini, so until that is built it is not possible. Blender converts between levels automatically, and Sator does not.

## Kits

Some structures are made of pieces that join: pipes, scaffolds, fences, tracks. A kit describes the pieces, and `grow` joins them.

- A **piece** has solids, which are the boxes it fills, a clearance, which has to stay empty, and sockets. How it looks is up to the application, which can copy a shape to the point of each piece by its name.
- A **socket** is where pieces join: one place, or a rail where they can join anywhere. Two joined sockets look at each other.
- A **rule** says what can join the sockets of one name, how it can be turned, and how often. How often is a field, so there can be dense and empty areas.

In the geometry each piece is a point, with `name`, `P` and `orient`. So a structure can start from points made in any other way, and anything that works on points works on the result.

Pieces never overlap, and neither do their clearances. A field decides where they can be, so a box to stay inside or a path to keep clear need no options of their own. When a piece leads nowhere, it can be taken back to try another way.

Growing in several steps gives each one its own rules: first the trunks, then branches from their sides, then what hangs from all of them. New pieces can inherit attributes, such as the number of their trunk.

`hang` adds lines between pieces, such as cables and ropes, and returns them as open polygons. They hang from sockets, longer than straight by some slack, and one that would go through a piece is not made.

Fewer pieces or lines than expected is not an error, so both also return a report: how many places there were, and how many stayed empty by chance, because something was in the way, or because they were outside the field. It can be printed as text, and says when a socket seems to look the wrong way.

## Errors

Errors are part of the API. For an agent, they are often the only way to find out what went wrong, so each one:

- says **what is wrong**, with the names, levels, sizes and numbers involved
- says **how to fix it**, when there is a clear way
- never suggests something that would not work
- has its own type and values, so that code can react without reading the text

When something works but can do less than expected, such as growing, its result says why.

A mistake is never corrected or ignored silently. An operation that cannot do what was asked returns an error, and does not do something similar instead.

For example: *the point attribute weight has size 1 and the field has size 3: to replace it, remove it first*.

## Partitioned worlds

A world too large to build at once is divided into cells, and each cell is generated when needed. One rule makes it possible:

**A result depends on seed and position, never on what was generated before it.**

A cell generated twice, or in a different order, is identical.

There is no operation for this, because fields and seeds are enough:

- **What crosses borders** is decided by fields of the position in the world, which give every cell the same answer. Each cell keeps what has its center inside.
- **What does not cross** grows with a field that keeps it inside its cell, so it cannot meet what grows in another.
- **The seed** of a cell is the hash of the seed of the world and the number of the cell.
- **Positions** count from the middle of the cell. A field adds where the cell is, with 64 bits, so nothing loses precision far away.

`examples/blocks.rs` builds a world of pipes this way. Its limit is that only the pipes cross borders, so nothing else is found on the planes between cells.

## Determinism

The same description, seed and version of Sator give the same result, bit for bit, on native and WebAssembly.

- Functions such as sine and cosine differ between platforms, so Sator uses its own implementation of them.
- Threads can change how long something takes, never the result.
- There is no hidden state: no global random generator, clock or environment.
- Seeds are 32-bit whole numbers. JavaScript cannot hold every 64-bit number exactly, so a larger seed could change when a saved chain passes through it.

It has been checked on x86-64 and in WebAssembly. Other processors, such as ARM, should give the same but have not been tried.

Work done on a GPU is outside this guarantee.

## Using it

- **From Rust**, natively or compiled to WebAssembly as part of an application.
- **From JavaScript**, with the `sator-wasm` package in `js`. It only creates grids for now.
- **The caller decides when and where it runs.** Sator starts no threads by itself, and its work can run on a background thread.
- **Results are plain arrays**, one per attribute, ready to be read directly. Points can be uploaded to a GPU as they are. *Planned:* triangles and normals for polygons.

## First version

- The data model: four levels, attributes and groups
- Fields: attributes, math, noise and randomness
- Operations: create a grid of points, delete by field, set an attribute from a field
- Primitives: polygons, closed and open

Added since:

- [Kits](#kits), to grow structures from pieces and hang lines between them
- Operations: merge, transform, copy to points

Everything else waits until it is asked for, including other kinds of primitive.

## How it grows

1. Only add what has been asked for, and its immediate family. No other features, options or experiments for later.
2. A family is the small set that people expect to find together. Asking for sine also brings cosine and tangent. Asking for union also brings intersection and subtraction. If it is not obvious that something belongs, it waits until it is asked for.
3. Before adding an operation, check whether a field already does it.
4. Prefer changing what exists to adding something new.
5. No benchmarks or optimization unless asked.
6. The API can change freely until 1.0.

## Open questions

1. **Layout of a saved chain.** How operations and fields are arranged in the JSON, and how it is versioned.
2. **Winding order.** Houdini's polygons are clockwise, while most real-time formats expect counter-clockwise. Following Houdini means converting on output.
3. **Custom operations.** Whether an application can add its own operations and fields without changing Sator.
