-- Three persistent settlement businesses. The counterparty is a stockroom rather than a login.
CREATE TABLE tbg_origins.farmer_stock (
    farmer smallint PRIMARY KEY CHECK (farmer BETWEEN 1 AND 3),
    stock integer[] NOT NULL CHECK (array_ndims(stock)=1 AND cardinality(stock)=3 AND 0<=ALL(stock) AND 999>=ALL(stock) AND array_position(stock,NULL) IS NULL),
    produced bigint NOT NULL DEFAULT 0 CHECK (produced >= 0),
    produced_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO tbg_origins.farmer_stock(farmer,stock)
    VALUES (1,ARRAY[48,12,0]),(2,ARRAY[12,0,48]),(3,ARRAY[12,48,0]);
CREATE TABLE tbg_origins.farmer_bags (
    world_id bigint NOT NULL DEFAULT 1 CHECK (world_id=1),
    character_id bigint PRIMARY KEY,
    revision bigint NOT NULL DEFAULT 0 CHECK (revision>=0),
    bag integer[] NOT NULL DEFAULT ARRAY[0,0,0] CHECK (array_ndims(bag)=1 AND cardinality(bag)=3 AND 0<=ALL(bag) AND 999>=ALL(bag) AND array_position(bag,NULL) IS NULL),
    gathered_at timestamptz,
    FOREIGN KEY (world_id,character_id) REFERENCES tbg_origins.characters
);
-- One immutable, balanced item transfer for each revision of a character's bag.
CREATE TABLE tbg_origins.farmer_transfers (
    character_id bigint NOT NULL REFERENCES tbg_origins.farmer_bags,
    revision bigint NOT NULL CHECK (revision>0),
    farmer smallint NOT NULL REFERENCES tbg_origins.farmer_stock,
    operation smallint NOT NULL CHECK(operation IN(1,2)),
    bag_after integer[] NOT NULL,
    stock_after integer[] NOT NULL,
    player_delta integer[] NOT NULL CHECK(cardinality(player_delta)=3 AND array_position(player_delta,NULL) IS NULL),
    farmer_delta integer[] GENERATED ALWAYS AS (ARRAY[-player_delta[1],-player_delta[2],-player_delta[3]]) STORED,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(character_id,revision)
);
GRANT SELECT,UPDATE ON tbg_origins.farmer_stock TO tbg_origins_runtime;
GRANT SELECT,INSERT,UPDATE ON tbg_origins.farmer_bags TO tbg_origins_runtime;
GRANT SELECT,INSERT ON tbg_origins.farmer_transfers TO tbg_origins_runtime;
