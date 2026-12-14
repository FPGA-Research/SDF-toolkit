"""TIMINGCHECK entries, one frozen class per check keyword."""

from sdf_toolkit._native import BidirectSkew as BidirectSkew
from sdf_toolkit._native import Hold as Hold
from sdf_toolkit._native import NoChange as NoChange
from sdf_toolkit._native import Period as Period
from sdf_toolkit._native import Recovery as Recovery
from sdf_toolkit._native import Recrem as Recrem
from sdf_toolkit._native import Removal as Removal
from sdf_toolkit._native import Setup as Setup
from sdf_toolkit._native import SetupHold as SetupHold
from sdf_toolkit._native import Skew as Skew
from sdf_toolkit._native import Width as Width

TwoPortCheck = Setup | Hold | Recovery | Removal | SetupHold | Recrem


TimingCheck = TwoPortCheck | Skew | BidirectSkew | NoChange | Width | Period
