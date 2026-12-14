#!/usr/bin/env python3
#
# Copyright 2020-2022 F4PGA Authors
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# SPDX-License-Identifier: Apache-2.0
"""SDF file writer, implemented by the ``sdf`` Rust crate.

Cell types and instances are written in sorted order; entries keep the
order of their cell list within each block.  The header writes only the
fields the file sets, so a file without ``TIMESCALE`` or ``DIVIDER``
round-trips without gaining one.
"""

from sdf_toolkit import _native
from sdf_toolkit.core.sdffile import SDFFile


def emit_sdf(timings: SDFFile, *, uppercase_celltype: bool = False) -> str:
    """Write a complete SDF file, cell types and instances in sorted order.

    Raises
    ------
    TypeError
        If an entry is not one of the model classes, or a number is not finite.
    """
    return _native.emit_sdf(timings, uppercase_celltype=uppercase_celltype)
