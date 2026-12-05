"""Small service silhouettes for the Explorer City cartographer's brass pins."""

SERVICES = (
    "explorer_bank", "resource_market", "weapon_workshop", "frontier_forge",
    "mount_stable", "mount_artisan", "explorer_lodge", "clan_hall",
    "expedition_center", "player_market", "resource_farm", "training_ground",
    "ancestral_museum", "explorer_tavern", "world_event_center", "frontier_apothecary",
    "explorer_outfitter", "ancestral_armory",
)


def paint(name, poly, line, oval):
    gold, pale, leaf, copper, sky, dark = "#edbd71", "#ffeed2", "#a5c785", "#df9366", "#9ed5cc", "#343830"
    if name == "explorer_bank":
        poly([(15,29),(19,21),(44,21),(49,29),(48,44),(16,44)], gold)
        line([(16,31),(48,31)], dark, 3)
        poly([(28,29),(36,29),(36,37),(28,37)], pale)
        oval((31,31,34,35), dark)
    elif name == "resource_market":
        poly([(15,29),(20,19),(44,19),(50,29),(47,33),(41,30),(35,33),(29,30),(23,33),(18,31)], copper)
        line([(20,32),(20,43),(45,43),(45,32)], pale, 3)
        line([(17,39),(47,39)], gold, 3)
    elif name == "weapon_workshop":
        line([(18,44),(47,17)], pale, 3)
        line([(17,22),(27,22),(38,28),(43,38),(44,45)], gold, 4)
        line([(17,22),(44,45)], copper, 1.8)
        poly([(42,16),(49,15),(48,23)], pale)
    elif name == "frontier_forge":
        poly([(13,25),(27,26),(29,23),(49,23),(47,30),(38,34),(35,37),(36,41),(42,42),(42,45),(22,45),(22,42),(28,40),(29,35),(24,32),(17,30)], pale)
        poly([(32,21),(30,17),(35,12),(38,17),(36,21)], copper)
    elif name == "mount_stable":
        poly([(19,18),(25,17),(24,30),(28,37),(35,38),(40,31),(39,18),(45,17),(47,31),(43,40),(37,45),(28,45),(21,39),(17,31)], gold)
        for x,y in ((22,25),(23,33),(41,25),(40,33),(31,41)): oval((x-1,y-1,x+1,y+1), dark)
    elif name == "mount_artisan":
        poly([(16,24),(22,21),(28,26),(37,27),(40,20),(47,21),(47,29),(41,35),(28,38),(18,33)], copper)
        line([(31,36),(30,45),(37,45),(39,37)], gold, 3)
    elif name == "explorer_lodge":
        poly([(18,18),(37,19),(43,23),(42,40),(38,44),(21,42),(18,38),(34,39),(37,36),(38,23),(20,23)], pale)
        line([(23,28),(33,28)], copper, 2)
        line([(24,33),(31,33)], copper, 2)
    elif name == "clan_hall":
        line([(20,17),(20,47)], gold, 3)
        poly([(22,17),(33,17),(45,22),(42,36),(35,33),(27,34),(22,31)], copper)
        poly([(28,22),(36,23),(36,28),(32,31),(28,27)], pale)
    elif name == "expedition_center":
        oval((17,17,47,47), gold)
        oval((20,20,44,44), dark)
        poly([(41,21),(35,35),(22,42),(29,29)], sky)
        poly([(41,21),(32,32),(29,29)], pale)
    elif name == "player_market":
        line([(32,18),(32,42),(39,44),(25,44)], gold, 3)
        line([(17,25),(32,20),(47,23)], pale, 3)
        for x,y in ((19,25),(45,23)):
            line([(x,y),(x-5,y+10),(x+5,y+10),(x,y)], gold, 1.8)
            poly([(x-6,y+10),(x+6,y+10),(x+3,y+14),(x-3,y+14)], sky)
    elif name == "resource_farm":
        line([(25,46),(39,17)], pale, 3)
        for x,y in ((28,37),(31,31),(34,25)):
            poly([(x,y),(x-8,y-3),(x-10,y-10),(x-3,y-8)], gold)
            poly([(x,y),(x+9,y-1),(x+13,y-7),(x+5,y-7)], leaf)
    elif name == "training_ground":
        for box,color in (((17,17,47,47),pale),((21,21,43,43),copper),((26,26,38,38),pale),((29,29,35,35),copper)):
            oval(box,color)
        line([(33,31),(46,17)], dark, 2)
    elif name == "ancestral_museum":
        oval((17,18,44,45), pale)
        line([(27,37),(29,40),(35,39),(40,34),(40,28),(36,24),(29,23),(24,27),(24,33),(28,35),(33,32),(31,28)], dark, 3)
        poly([(39,35),(49,33),(47,42),(38,44)], gold)
    elif name == "explorer_tavern":
        line([(40,25),(47,25),(48,29),(46,35),(40,37)], pale, 4)
        poly([(19,22),(40,22),(39,43),(21,44)], gold)
        line([(24,28),(25,38)], copper, 2)
        for x,y in ((21,22),(27,20),(34,21),(38,23)): oval((x-4,y-3,x+4,y+3), pale)
    elif name == "world_event_center":
        poly([(32,13),(43,25),(39,39),(32,47),(23,38),(20,26)], sky)
        line([(32,15),(28,28),(32,45),(36,28),(32,15)], pale, 2)
        line([(22,27),(28,28),(36,28),(42,25)], dark, 1.6)
    elif name == "frontier_apothecary":
        poly([(26,16),(37,16),(36,20),(35,20),(35,28),(44,39),(43,44),(20,44),(19,39),(28,28),(28,20),(26,20)], pale)
        poly([(25,35),(38,35),(42,41),(23,41)], leaf)
        line([(28,18),(36,18)], gold, 2)
    elif name == "explorer_outfitter":
        # A tunic on its hanger, with the needle and thread that made it.
        line([(25,17),(32,13),(39,17)], dark, 1.6)
        poly([(24,18),(29,16),(32,20),(35,16),(40,18),(47,26),(42,30),(40,27),(40,45),(24,45),(24,27),(22,30),(17,26)], copper)
        line([(32,20),(32,44)], dark, 1.4)
        line([(25,34),(39,34)], gold, 2)
        line([(43,44),(50,36)], pale, 1.6)
        oval((48,33,51,36), pale)
    elif name == "ancestral_armory":
        # A bone-plated chest guard under a crested helmet.
        poly([(22,30),(32,27),(42,30),(41,46),(32,50),(23,46)], pale)
        for y in (34,39,44):
            line([(24,y),(32,y-2),(40,y)], dark, 1.4)
        poly([(24,26),(25,19),(32,15),(39,19),(40,26),(32,24)], gold)
        line([(32,15),(32,11)], copper, 2.4)
