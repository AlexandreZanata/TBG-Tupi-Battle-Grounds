"""Layer eases shared by every set (ART-017 Layering), so pieces of different sets stack in one order.

Through the belt zone (0.94 m to the trousers' top at 1.085 m) legs stay closest, chest pieces sit over
them, and belts over both. Below 0.50 m legs stay under boots. Bigger pieces (cuirasses, coats) may add to
these floors outside the belt zone.
"""

LEGS_BELT = 0.006       # trousers, leg guards and greaves' seat through the belt zone
CHEST_BELT = 0.012      # tunics, jerkins, coats and cuirasses through the belt zone
BELT = 0.019            # waist belts and sashes
LEGS_SHIN = 0.009       # the most a leg piece may lift below 0.50 m
BOOT_SHIN = 0.012       # the least a boot shaft lifts below 0.50 m
