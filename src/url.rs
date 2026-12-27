use crate::error::RequestError;

/// QueryParam
#[derive(Clone, Debug, PartialEq)]
pub struct QueryParam {
    /// The name of the query parameter
    pub name: String,
    /// Value of the query parameter
    pub value: String,
}

/// URL struct
#[derive(Debug, Clone, PartialEq)]
pub struct Url {
    /// Is url uses https
    pub is_https: bool,
    /// Host name or IPv6 address without brackets or userinfo
    pub host: String,
    /// Query parameters ([`QueryParam`]) in [`Vec`]
    pub query_params: Vec<QueryParam>,
    /// Port number
    pub port: u16,
    /// Paths
    pub paths: Vec<String>,
}

impl Url {
    /// Builds a URL from a string
    /// * `url_string` - The URL string
    /// ## Returns
    /// [`Url`] if the URL was successfully parsed else [`RequestError::MalformedUrl`]
    /// ## Example
    /// ```rust
    /// use menemen::url::Url;
    /// let url = Url::build_from_string("https://behemehal.org/test?qtest=123".to_string()).unwrap();
    ///
    /// assert_eq!(url.is_https, true);
    /// assert_eq!(url.host, "behemehal.org".to_string());
    /// assert_eq!(url.query_params.len(), 1);
    /// assert_eq!(url.query_params[0].name, "qtest".to_string());
    /// assert_eq!(url.query_params[0].value, "123".to_string());
    /// assert_eq!(url.port, 443);
    /// assert_eq!(url.paths.len(), 1);
    /// assert_eq!(url.paths[0], "test".to_string());
    /// ```
    pub fn build_from_string(url: String) -> Result<Url, RequestError> {
        // A fragment is client-side only and must never reach the server.
        let url = match url.split_once('#') {
            Some((before_fragment, _)) => before_fragment.to_string(),
            None => url,
        };

        // Split the query off before host and path parsing. Otherwise a URL
        // with a query but no path ("http://example.com?q=1") folds the query
        // into the hostname.
        let (authority_and_path, query_string) = match url.split_once('?') {
            Some((before_query, query)) => (before_query.to_string(), Some(query.to_string())),
            None => (url.clone(), None),
        };

        let (protocol, rest) = authority_and_path
            .split_once("://")
            .unwrap_or(("http", &authority_and_path));
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        // Userinfo is not part of the host and does not imply authentication.
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
        let (host, port) = if let Some(literal) = host_port.strip_prefix('[') {
            let (host, suffix) = literal.split_once(']').ok_or(RequestError::MalformedUrl)?;
            host.parse::<std::net::Ipv6Addr>()
                .map_err(|_| RequestError::MalformedUrl)?;
            let port = if suffix.is_empty() {
                None
            } else {
                Some(suffix.strip_prefix(':').ok_or(RequestError::MalformedUrl)?)
            };
            (host, port)
        } else {
            if host_port.contains(['[', ']']) {
                return Err(RequestError::MalformedUrl);
            }
            match host_port.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (host_port, None),
            }
        };
        if host.is_empty() {
            return Err(RequestError::MalformedUrl);
        }
        let port = match port {
            Some(value) => value
                .parse::<u16>()
                .map_err(|_| RequestError::MalformedUrl)?,
            None if protocol == "https" => 443,
            None => 80,
        };
        let paths = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').map(str::to_owned).collect()
        };

        let query_params = match query_string {
            Some(query) if !query.is_empty() => query
                .split("&")
                .filter(|pair| !pair.is_empty())
                .map(|pair| match pair.split_once('=') {
                    Some((name, value)) => QueryParam {
                        name: name.to_string(),
                        value: value.to_string(),
                    },
                    None => QueryParam {
                        name: pair.to_string(),
                        value: String::new(),
                    },
                })
                .collect::<Vec<QueryParam>>(),
            _ => Vec::new(),
        };

        Ok(Url {
            is_https: protocol == "https",
            host: host.to_owned(),
            port,
            paths,
            query_params,
        })
    }

    // HTTP Host headers and redirect URLs need brackets, socket lookups do not.
    pub(crate) fn authority(&self) -> String {
        let mut host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let default_port = if self.is_https { 443 } else { 80 };
        if self.port != default_port {
            host.push(':');
            host.push_str(&self.port.to_string());
        }
        host
    }

    /// Join url parameters according to the url scheme
    /// ## Returns
    /// String of joined parameters
    ///
    /// ## Example
    /// ```
    /// use menemen::url::Url;
    /// let url = Url::build_from_string("https://behemehal.org/test?first=test&second=test".to_string()).unwrap();
    /// let joiner_query_params = url.join_query_params();
    /// assert_eq!(joiner_query_params, "first=test&second=test".to_string());
    /// ```
    pub fn join_query_params(&self) -> String {
        self.query_params
            .clone()
            .into_iter()
            .map(|x| format!("{}={}", x.name, x.value))
            .collect::<Vec<String>>()
            .join("&")
    }
}
