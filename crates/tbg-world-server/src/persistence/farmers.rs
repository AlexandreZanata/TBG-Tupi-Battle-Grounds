//! Settle an authorized farmer exchange, both inventories and the replayable ledger receipt atomically.
use super::{StorageError, commit_failure};
use tbg_world_protocol::FarmNotice;
use tokio_postgres::{Client, Row, Transaction};

#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub character: i64,
    pub farmer: u8,
    pub operation: u8,
    pub revision: u64,
    pub give: [u8; 2],
    pub take: [u8; 2],
}
fn unavailable(_: tokio_postgres::Error) -> StorageError {
    StorageError::Unavailable
}

fn counts(row: &Row, column: &str) -> Result<[u16; 3], StorageError> {
    let array: Vec<i32> = row.try_get(column).map_err(unavailable)?;
    let [a, b, c]: [i32; 3] = array.try_into().map_err(|_| StorageError::Incompatible)?;
    let qty = |q: i32| {
        u16::try_from(q)
            .ok()
            .filter(|q| *q <= 999)
            .ok_or(StorageError::Incompatible)
    };
    Ok([qty(a)?, qty(b)?, qty(c)?])
}
pub(super) async fn perform(client: &mut Client, r: Request) -> Result<FarmNotice, StorageError> {
    let tx = client.transaction().await.map_err(unavailable)?;
    let result = apply(&tx, r).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(result)
}

async fn apply(tx: &Transaction<'_>, r: Request) -> Result<FarmNotice, StorageError> {
    let who = r.character;
    let farmer = i16::from(r.farmer);
    tx.execute(
        "INSERT INTO tbg_origins.farmer_bags(character_id) VALUES ($1) ON CONFLICT DO NOTHING",
        &[&who],
    )
    .await
    .map_err(unavailable)?;
    let actor=tx.query_one("SELECT revision,bag, gathered_at IS NULL OR gathered_at <= now()-interval '20 seconds' AS ready FROM tbg_origins.farmer_bags WHERE character_id=$1 FOR UPDATE",&[&who]).await.map_err(unavailable)?;
    let mut current: i64 = actor.try_get("revision").map_err(unavailable)?;
    let mut carried = counts(&actor, "bag")?;
    let shared: bool = tx
        .query_one(
            "SELECT to_regclass('tbg_origins.inventory_slots') IS NOT NULL",
            &[],
        )
        .await
        .map_err(unavailable)?
        .get(0);
    if shared {
        super::ground::goods::lock(tx, who).await?;
        let available = super::ground::goods::amounts(tx, who).await?;
        if available != carried {
            current = current.checked_add(1).ok_or(StorageError::Incompatible)?;
            carried = available;
        }
        tx.execute("UPDATE tbg_origins.farmer_bags SET revision=$2,bag=$3,slots_imported=true WHERE character_id=$1",&[&who,&current,&carried.map(i32::from).to_vec()]).await.map_err(unavailable)?;
    }
    // Every writer acquires the player's row first, then the merchant's row.
    let shop=tx.query_one("SELECT stock, least(48,greatest(0,floor(extract(epoch FROM now()-produced_at)/120)))::integer AS cycles FROM tbg_origins.farmer_stock WHERE farmer=$1 FOR UPDATE",&[&farmer]).await.map_err(unavailable)?;
    let mut stock = counts(&shop, "stock")?;
    let output = usize::from(r.give[0]);
    let cycles: i32 = shop.try_get("cycles").map_err(unavailable)?;
    if cycles > 0 {
        let produced = (cycles as u16).min(48u16.saturating_sub(stock[output]));
        stock[output] += produced;
        let values = stock.map(i32::from).to_vec();
        tx.execute("UPDATE tbg_origins.farmer_stock SET stock=$2,produced_at=now(),produced=produced+$3 WHERE farmer=$1",&[&farmer,&values,&i64::from(produced)]).await.map_err(unavailable)?;
    }
    let mut notice = FarmNotice {
        farmer: r.farmer,
        result: 0,
        revision: current as u64,
        bag: carried,
        stock,
    };
    if r.operation == 0 {
        return Ok(notice);
    }
    if r.revision != notice.revision {
        if let Some(revision)=r.revision.checked_add(1).and_then(|v|i64::try_from(v).ok())
            && let Some(row)=tx.query_opt("SELECT bag_after,stock_after FROM tbg_origins.farmer_transfers WHERE character_id=$1 AND revision=$2 AND farmer=$3 AND operation=$4",&[&who,&revision,&farmer,&i16::from(r.operation)]).await.map_err(unavailable)? {
            return Ok(FarmNotice{farmer:r.farmer,result:r.operation,revision:revision as u64,bag:counts(&row,"bag_after")?,stock:counts(&row,"stock_after")?});
        }
        notice.result = 3;
        return Ok(notice);
    }
    let help = r.operation == 2;
    if help && (r.farmer != 1 || !actor.try_get::<_, bool>("ready").map_err(unavailable)?) {
        notice.result = 5;
        return Ok(notice);
    }
    let mut delta = [0i32; 3];
    if help {
        delta[0] = 2;
    } else {
        delta[output] += i32::from(r.give[1]);
        delta[usize::from(r.take[0])] -= i32::from(r.take[1]);
    }
    let bag = std::array::from_fn::<_, 3, _>(|i| i32::from(notice.bag[i]) + delta[i]);
    let stock = std::array::from_fn::<_, 3, _>(|i| i32::from(notice.stock[i]) - delta[i]);
    if bag.iter().chain(&stock).any(|q| !(0..=999).contains(q)) {
        notice.result = 4;
        return Ok(notice);
    }
    if shared && !super::ground::goods::adjust(tx, who, delta).await? {
        notice.result = 4;
        return Ok(notice);
    }
    let next = current.checked_add(1).ok_or(StorageError::Incompatible)?;
    tx.execute("UPDATE tbg_origins.farmer_bags SET revision=$2,bag=$3,gathered_at=CASE WHEN $4 THEN now() ELSE gathered_at END WHERE character_id=$1",&[&who,&next,&bag.to_vec(),&help]).await.map_err(unavailable)?;
    tx.execute(
        "UPDATE tbg_origins.farmer_stock SET stock=$2 WHERE farmer=$1",
        &[&farmer, &stock.to_vec()],
    )
    .await
    .map_err(unavailable)?;
    tx.execute("INSERT INTO tbg_origins.farmer_transfers(character_id,revision,farmer,operation,player_delta,bag_after,stock_after) VALUES($1,$2,$3,$4,$5,$6,$7)",&[&who,&next,&farmer,&i16::from(r.operation),&delta.to_vec(),&bag.to_vec(),&stock.to_vec()]).await.map_err(unavailable)?;
    Ok(FarmNotice {
        farmer: r.farmer,
        result: r.operation,
        revision: next as u64,
        bag: bag.map(|q| q as u16),
        stock: stock.map(|q| q as u16),
    })
}
