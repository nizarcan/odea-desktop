//! Server album orders and inclusive year ranges.
use super::api::{Album, Client};

/// Albums in one shelf on Home, and in the random selection.
pub const SAMPLE_SIZE: usize = 60;

pub struct Batch {
    pub albums: Vec<Album>,
    pub more: bool,
}

impl std::ops::Deref for Batch {
    type Target = [Album];
    fn deref(&self) -> &[Album] {
        &self.albums
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    Newest,
    Name,
    Frequent,
    Recent,
    Random,
    Year { from: u16, to: u16 },
}

impl Order {
    pub fn years(from: &str, to: &str) -> Option<Self> {
        let (from, to) = (from.trim().parse().ok()?, to.trim().parse().ok()?);
        (from > 0 && from <= to && to <= 9999).then_some(Self::Year { from, to })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Name => "alphabeticalByName",
            Self::Frequent => "frequent",
            Self::Recent => "recent",
            Self::Random => "random",
            Self::Year { .. } => "byYear",
        }
    }
    pub fn encode(self) -> String {
        match self {
            Self::Year { from, to } => format!("year:{from}:{to}"),
            _ => self.name().into(),
        }
    }
    pub fn decode(value: &str) -> Option<Self> {
        Some(match value {
            "newest" => Self::Newest,
            "alphabeticalByName" => Self::Name,
            "frequent" => Self::Frequent,
            "recent" => Self::Recent,
            "random" => Self::Random,
            other => {
                let (from, to) = other.strip_prefix("year:")?.split_once(':')?;
                return Self::years(from, to);
            }
        })
    }
}

impl Client {
    pub async fn album_list(
        &self,
        offset: usize,
        order: Order,
        size: usize,
    ) -> Result<Batch, String> {
        let mut params = vec![("type", order.name().into())];
        if let Order::Year { from, to } = order {
            if from == 0 || from > to || to > 9999 {
                return Err("Enter a valid inclusive year range.".into());
            }
            params.extend([("fromYear", from.to_string()), ("toYear", to.to_string())]);
        }
        self.album_batch(params, offset, size).await
    }

    pub(super) async fn album_batch(
        &self,
        mut params: Vec<(&str, String)>,
        offset: usize,
        size: usize,
    ) -> Result<Batch, String> {
        params.extend([("size", size.to_string()), ("offset", offset.to_string())]);
        #[derive(serde::Deserialize)]
        struct AlbumList2 {
            #[serde(default)]
            album: Option<Vec<Album>>,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Body {
            status: Option<String>,
            error: Option<super::api::SubsonicError>,
            album_list2: Option<AlbumList2>,
        }
        impl super::api::SubsonicBody for Body {
            fn status(&self) -> Option<&str> {
                self.status.as_deref()
            }
            fn error_code(&self) -> Option<u64> {
                self.error.as_ref().and_then(|e| e.code)
            }
        }
        let (body, total): (Body, _) = self
            .checked_page_typed("getAlbumList2", &params)
            .await
            .map_err(|e| e.to_string())?;
        let albums = body
            .album_list2
            .ok_or("The server returned no album list.")?
            .album
            .unwrap_or_default();
        if albums.len() > size || albums.iter().any(|a| a.id.is_empty()) {
            return Err("The server returned an invalid album page.".into());
        }
        let end = offset + albums.len();
        Ok(Batch {
            more: albums.len() == size && total.is_none_or(|total| end < total),
            albums,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        navidrome::test_server::{Server, response},
        settings::ProxyConfig,
    };
    #[test]
    fn year_ranges_validate_and_round_trip() {
        for (from, to) in [("1990", "1999"), ("2000", "2000"), ("1", "9999")] {
            let order = Order::years(from, to).unwrap();
            assert_eq!(Order::decode(&order.encode()), Some(order));
        }
        for (from, to) in [
            ("", "2000"),
            ("199x", "2000"),
            ("2001", "2000"),
            ("0", "1"),
            ("1", "10000"),
            ("-1", "2000"),
        ] {
            assert!(Order::years(from, to).is_none());
        }
    }
    #[tokio::test]
    async fn inclusive_year_bounds_and_server_orders_use_the_album_endpoint() {
        for order in [
            Order::Year {
                from: 1990,
                to: 1999,
            },
            Order::Year {
                from: 2000,
                to: 2000,
            },
            Order::Frequent,
            Order::Recent,
            Order::Random,
        ] {
            let server = Server::spawn(move |request| {
                let url = reqwest::Url::parse(&format!(
                    "http://localhost{}",
                    request.split_whitespace().nth(1).unwrap()
                ))
                .unwrap();
                let pairs: std::collections::HashMap<_, _> = url.query_pairs().collect();
                assert!(url.path().ends_with("getAlbumList2.view"));
                assert_eq!(pairs.get("type").unwrap(), order.name());
                assert_eq!(pairs.get("offset").unwrap(), "0");
                assert_eq!(pairs.get("size").unwrap(), "200");
                if let Order::Year { from, to } = order {
                    assert_eq!(pairs.get("fromYear").unwrap(), &from.to_string());
                    assert_eq!(pairs.get("toYear").unwrap(), &to.to_string());
                }
                // A fresh account has no reported listening history.
                response(
                    "200 OK",
                    "",
                    br#"{"subsonic-response":{"status":"ok","albumList2":{}}}"#,
                )
            });
            let client =
                Client::new(&server.url, "listener", "dummy".into(), &ProxyConfig::Off).unwrap();
            let batch = client.album_list(0, order, 200).await.unwrap();
            assert!(batch.albums.is_empty() && !batch.more);
        }
    }
    #[tokio::test]
    async fn a_full_page_ends_the_list_when_the_server_reports_its_length() {
        for (offset, total, more) in [
            (0, "", true),
            (0, "X-Total-Count: 4\r\n", true),
            (2, "X-Total-Count: 4\r\n", false),
            (2, "X-Total-Count: many\r\n", true),
        ] {
            let server = Server::spawn(move |_| {
                response(
                    "200 OK",
                    total,
                    br#"{"subsonic-response":{"status":"ok","albumList2":{"album":[{"id":"a","name":"A"},{"id":"b","name":"B"}]}}}"#,
                )
            });
            let client =
                Client::new(&server.url, "listener", "dummy".into(), &ProxyConfig::Off).unwrap();
            let batch = client.album_list(offset, Order::Name, 2).await.unwrap();
            assert_eq!(batch.more, more, "{offset} {total}");
        }
    }
}
