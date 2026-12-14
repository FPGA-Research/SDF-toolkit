"""DELAY and pulse-limit entries, with the port and condition types every entry shares.

Each entry kind is its own frozen class with only the fields its SDF
construct has. {attr}`Iopath.key` and its siblings return an {class}`ArcKey`
built from the construct itself, so merge and diff match entries by the arc
they time rather than by a generated name.
"""

from sdf_toolkit._native import ArcKey as ArcKey
from sdf_toolkit._native import Cond as Cond
from sdf_toolkit._native import CondElse as CondElse
from sdf_toolkit._native import Device as Device
from sdf_toolkit._native import Interconnect as Interconnect
from sdf_toolkit._native import Iopath as Iopath
from sdf_toolkit._native import NetDelay as NetDelay
from sdf_toolkit._native import PathPulse as PathPulse
from sdf_toolkit._native import PathPulsePercent as PathPulsePercent
from sdf_toolkit._native import Port as Port
from sdf_toolkit._native import PortSpec as PortSpec
from sdf_toolkit._native import Retain as Retain
from sdf_toolkit._native import TimingPortSpec as TimingPortSpec

DelayEntry = Iopath | Port | Interconnect | Device | NetDelay


PulseEntry = PathPulse | PathPulsePercent
