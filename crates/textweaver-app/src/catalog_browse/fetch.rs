//! One request for the browser, on a thread of its own: a catalog page,
//! or a search (its OpenSearch description first when it has one, then
//! the first page of results). The reader's Escape sets the cancel flag
//! the client looks at during every wait.
//!
//! Every address is built by joining a link to the server's own address
//! ([`Address::join`]), so a key's secret mark carries on, and the full
//! address lives only in this thread for the moment of the request.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};

use textweaver_catalog::{
    CatalogError, Context, FillError, NotCatalog, Page, SearchTarget, SecretLink, SecretPrefix,
    parse_description, parse_page,
};

use crate::catalog_http::{Address, Cancel, Client, Failure, Reason, Request};

/// What a request came to.
#[derive(Debug)]
pub(crate) enum Fetched {
    /// A page, read.
    Page(Box<Page>),
    /// The client's failure, or one of textweaver's fixed reasons.
    Failed(Failure),
    /// The answer was not a catalog, and what it was instead.
    NotCatalog(NotCatalog),
    /// The catalog's search offers no template textweaver can fill.
    NoSearch,
    /// The words typed could not be searched for.
    Words(FillError),
    /// Nothing was asked: the server changed and could not be opened
    /// again, for the reason in words.
    NotSent(String),
}

/// What to ask for.
#[derive(Clone, Debug)]
pub(crate) enum Want {
    /// The page at this link.
    Page(SecretLink),
    /// A search for these words in this target.
    Search(SearchTarget, String),
}

/// What the request needs to know of its server.
pub(crate) struct Target {
    pub client: Arc<Client>,
    pub prefix: Option<SecretPrefix>,
    pub prefer_json: bool,
}

/// The address of `link` on the server: joined to the server's own
/// address, so the secret mark carries; `None` when it does not pass.
pub(crate) fn address_of(
    server: &Address,
    prefix: Option<&SecretPrefix>,
    link: &SecretLink,
) -> Option<Address> {
    let whole = link.address(prefix)?;
    server.join(&whole).ok()
}

/// Starts the request on its own thread: its answer comes on the
/// receiver, once.
pub(crate) fn start(target: Target, want: Want) -> (Receiver<Fetched>, Cancel) {
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let fetched = run(&target, want, &flag);
        // The browser may have gone; nobody to tell then.
        let _ = tx.send(fetched);
    });
    (rx, cancel)
}

/// The request itself.
pub(crate) fn run(target: &Target, want: Want, cancel: &Cancel) -> Fetched {
    let link = match want {
        Want::Page(link) => link,
        Want::Search(search, words) => match search_link(target, search, &words, cancel) {
            Ok(link) => link,
            Err(f) => return f,
        },
    };
    let Some(address) = address_of(target.client.server(), target.prefix.as_ref(), &link) else {
        return Fetched::Failed(Failure::AddressRefused);
    };
    page(target, address, cancel)
}

/// The first page of results' link for `words`.
fn search_link(
    target: &Target,
    search: SearchTarget,
    words: &str,
    cancel: &Cancel,
) -> Result<SecretLink, Fetched> {
    let template = match search {
        SearchTarget::Template(t) => t,
        SearchTarget::Description(link) => {
            let Some(address) = address_of(target.client.server(), target.prefix.as_ref(), &link)
            else {
                return Err(Fetched::Failed(Failure::AddressRefused));
            };
            let reply = get(target, address, cancel)?;
            let base = reply.address.expose();
            let context = Context::new(&base, target.prefix.as_ref())
                .map_err(|_| Fetched::Failed(Reason::Unreadable.into()))?;
            match parse_description(&reply.body, &context) {
                Ok(Some(t)) => t,
                Ok(None) => return Err(Fetched::NoSearch),
                Err(e) => return Err(catalog_error(e)),
            }
        }
    };
    template.fill(words).map_err(Fetched::Words)
}

/// A page at `address`, read.
fn page(target: &Target, address: Address, cancel: &Cancel) -> Fetched {
    let reply = match get(target, address, cancel) {
        Ok(r) => r,
        Err(f) => return f,
    };
    let base = reply.address.expose();
    let Ok(context) = Context::new(&base, target.prefix.as_ref()) else {
        return Fetched::Failed(Reason::Unreadable.into());
    };
    match parse_page(&reply.body, &context, reply.content_type.as_deref()) {
        Ok(page) => Fetched::Page(Box::new(page)),
        Err(e) => catalog_error(e),
    }
}

/// One GET: a reply with a status of success, or what failed.
fn get(
    target: &Target,
    address: Address,
    cancel: &Cancel,
) -> Result<crate::catalog_http::Reply, Fetched> {
    let request = Request::page(address, target.prefer_json).cancel(Arc::clone(cancel));
    let reply = target.client.get(&request).map_err(Fetched::Failed)?;
    if let Some(f) = reply.failure() {
        return Err(Fetched::Failed(f));
    }
    Ok(reply)
}

/// What a parse error means to the reader.
fn catalog_error(e: CatalogError) -> Fetched {
    match e {
        CatalogError::NotACatalog(kind) => Fetched::NotCatalog(kind),
        CatalogError::TooLarge => Fetched::Failed(Reason::TooLarge.into()),
        _ => Fetched::Failed(Reason::Unreadable.into()),
    }
}
