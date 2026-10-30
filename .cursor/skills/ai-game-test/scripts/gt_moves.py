"""The standard move list of `sweep`: every input class of a unit, in key script form.

Levers are relative to the lock target: `up` is towards it. `jump,wait:70,jump:450` is a boost dash
(two taps, the second held), so `...,up+melee` from it is a BD melee.
"""
from __future__ import annotations

BOOST_DASH = "jump,wait:70,jump:450"

STANDARD_MOVES = {
    "main": "shoot",
    "main_charge": "shoot:2200",
    "melee_n": "melee,wait:350,melee,wait:350,melee",
    "melee_front": "up+melee",
    "melee_back": "down+melee",
    "melee_left": "left+melee",
    "melee_right": "right+melee",
    "melee_bd": f"{BOOST_DASH},up+melee",
    "sub_n": "shoot+melee",
    "sub_front": "up+shoot+melee",
    "sub_back": "down+shoot+melee",
    "sub_left": "left+shoot+melee",
    "sub_right": "right+shoot+melee",
    "special_shot_n": "shoot+jump",
    "special_shot_front": "up+shoot+jump",
    "special_shot_back": "down+shoot+jump",
    "special_shot_left": "left+shoot+jump",
    "special_shot_right": "right+shoot+jump",
    "special_melee_n": "melee+jump",
    "special_melee_front": "up+melee+jump",
    "special_melee_back": "down+melee+jump",
    "special_melee_left": "left+melee+jump",
    "special_melee_right": "right+melee+jump",
    "boost_dash": BOOST_DASH,
    "step_left": "left,wait:60,left",
    "burst": "shoot+melee+jump",
}
