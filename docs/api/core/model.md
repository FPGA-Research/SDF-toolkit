# Data model

The model is split by SDF construct. {mod}`sdf_toolkit.core.values` holds the
numbers every entry carries, and {mod}`sdf_toolkit.core.sdffile` holds the file
that collects the entries.

Each class is a Rust class from the `sdf` crate, exposed through PyO3. The
entries and {class}`~sdf_toolkit.core.sdffile.SDFHeader` are frozen and
hashable; `replace(**changes)` returns a changed copy and runs the constructor
checks again. A constructor raises {class}`~sdf_toolkit.core.values.SDFModelError`
for a non-finite number. {class}`~sdf_toolkit.core.sdffile.SDFFile` keeps a
settable `header` and a mutable `cells` dict.

## Keyword enums

```{eval-rst}
.. automodule:: sdf_toolkit.core.enums
   :members:
   :undoc-members:
   :show-inheritance:
```

## Numbers and delay values

```{eval-rst}
.. automodule:: sdf_toolkit.core.values
   :members:
   :undoc-members:
   :show-inheritance:
```

## Timescale scaling

```{eval-rst}
.. automodule:: sdf_toolkit.core.utils
   :members:
   :undoc-members:
   :show-inheritance:
```

## Delay and pulse entries

```{eval-rst}
.. automodule:: sdf_toolkit.core.delays
   :members:
   :undoc-members:
   :show-inheritance:
```

## Timing checks

```{eval-rst}
.. automodule:: sdf_toolkit.core.checks
   :members:
   :undoc-members:
   :show-inheritance:
```

## Timing environment

```{eval-rst}
.. automodule:: sdf_toolkit.core.timingenv
   :members:
   :undoc-members:
   :show-inheritance:
```

## File, header and labels

```{eval-rst}
.. automodule:: sdf_toolkit.core.sdffile
   :members:
   :undoc-members:
   :show-inheritance:
```
