package dev.ferrisidea.mobile

import android.net.http.X509TrustManagerExtensions
import java.lang.reflect.Proxy
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLSession
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager
import uniffi.ferris_idea_mobile.CertificateCheck
import uniffi.ferris_idea_mobile.CertificateException

/**
 * Whether Android trusts the certificate of a Git host (SPEC-0326 v15 behaviour 89): the system's
 * own check for TLS servers with its roots and the app's network security configuration, and its
 * check that the certificate is for this host, which the core makes too. Nothing
 * here lets a certificate through that the system refuses.
 */
class SystemTrust : CertificateCheck {
    override fun check(host: String, chain: List<ByteArray>) {
        try {
            val factory = CertificateFactory.getInstance("X.509")
            val certificates =
                chain.map { factory.generateCertificate(it.inputStream()) as X509Certificate }
            val managers =
                TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
                    .apply { init(null as KeyStore?) }
                    .trustManagers
            val system = managers.filterIsInstance<X509TrustManager>().single()
            // "GENERIC" is what Android's own TLS names the kind of a TLS 1.3 certificate.
            X509TrustManagerExtensions(system)
                .checkServerTrusted(certificates.toTypedArray(), "GENERIC", host)
            // The check above takes the host only to choose its rules, not to compare the name.
            if (!HttpsURLConnection.getDefaultHostnameVerifier().verify(host, session(certificates))) {
                throw CertificateException.Refused("it is for another host than $host")
            }
        } catch (e: CertificateException) {
            throw e
        } catch (e: Exception) {
            throw CertificateException.Refused(e.message ?: e.javaClass.simpleName)
        }
    }

    /** What the system's host name check reads of a connection: its certificates. */
    private fun session(chain: List<X509Certificate>): SSLSession =
        Proxy.newProxyInstance(SystemTrust::class.java.classLoader, arrayOf(SSLSession::class.java)) { _, method, _ ->
            if (method.name == "getPeerCertificates") chain.toTypedArray()
            else throw UnsupportedOperationException(method.name)
        } as SSLSession
}
