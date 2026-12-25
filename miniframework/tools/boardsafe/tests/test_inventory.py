"""One physical board belongs to one app."""
from dataclasses import replace

from boardsafe.inventory import duplicates
from test_probe import board


def test_two_apps_cannot_claim_one_board(tmp_path):
    first = board(tmp_path)
    other = replace(first, app='nanacoin', id='s2', mac=first.mac.upper())
    assert duplicates([first, replace(first, mac=''), replace(other, mac='')]) == []
    assert duplicates([first, other]) == ['80:65:99:f0:7b:68 is claimed by housemetrics/s2 and nanacoin/s2']
