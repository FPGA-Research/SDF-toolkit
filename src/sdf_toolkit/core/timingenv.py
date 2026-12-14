"""TIMINGENV entries, one frozen class per constraint or environment keyword."""

from sdf_toolkit._native import Arrival as Arrival
from sdf_toolkit._native import ConstraintPath as ConstraintPath
from sdf_toolkit._native import Departure as Departure
from sdf_toolkit._native import DiffConstraint as DiffConstraint
from sdf_toolkit._native import PathConstraint as PathConstraint
from sdf_toolkit._native import PeriodConstraint as PeriodConstraint
from sdf_toolkit._native import SkewConstraint as SkewConstraint
from sdf_toolkit._native import Slack as Slack
from sdf_toolkit._native import SumConstraint as SumConstraint
from sdf_toolkit._native import Waveform as Waveform
from sdf_toolkit._native import WaveformEdge as WaveformEdge

TimingEnvEntry = (
    PathConstraint
    | SumConstraint
    | DiffConstraint
    | PeriodConstraint
    | SkewConstraint
    | Arrival
    | Departure
    | Slack
    | Waveform
)
